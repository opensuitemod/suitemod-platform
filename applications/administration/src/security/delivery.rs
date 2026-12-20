//! One PostgreSQL transaction creates the account change and its encrypted message.
//! Delivery is leased, so no network call holds an account lock.
use super::{digest, random_token};
use laravel::{
    console::Console,
    db::{self, Transaction},
    http::Request,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{env, time::Duration};

mod transport;
use transport::{Outcome, send};

pub(super) fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|s| !s.trim().is_empty())
}
pub fn driver() -> String {
    if cfg!(feature = "fixtures") {
        return "file".into();
    }
    setting("SUITEMOD_MAIL").unwrap_or_else(|| "file".into())
}
pub fn problems() -> Vec<&'static str> {
    let mut missing = vec![];
    let mode = driver();
    let required: &[&str] = match mode.as_str() {
        "file" => &["SUITEMOD_MAIL_DIR"],
        "resend" => &["MAIL_FROM_ADDRESS", "RESEND_KEY"],
        "smtp" => &[
            "MAIL_FROM_ADDRESS",
            "MAIL_HOST",
            "MAIL_USERNAME",
            "MAIL_PASSWORD",
        ],
        _ => return vec!["Set SUITEMOD_MAIL to file, resend or smtp"],
    };
    for &key in required {
        if setting(key).is_none() {
            missing.push(key)
        }
    }
    if mode == "file"
        && let Some(dir) = setting("SUITEMOD_MAIL_DIR")
    {
        use std::os::unix::fs::PermissionsExt;
        let path = std::path::Path::new(&dir);
        if !path.is_absolute()
            || !path
                .symlink_metadata()
                .is_ok_and(|m| m.is_dir() && m.permissions().mode() & 0o777 == 0o700)
        {
            missing.push("Use a private absolute directory with mode 0700");
        }
    }
    if mode != "file"
        && setting("MAIL_FROM_ADDRESS").is_some_and(|v| v.parse::<lettre::Address>().is_err())
    {
        missing.push("Invalid MAIL_FROM_ADDRESS")
    }
    if mode == "smtp" && setting("MAIL_PORT").is_some_and(|v| v.parse::<u16>().is_err() || v == "0")
    {
        missing.push("Invalid MAIL_PORT")
    }
    if mode == "resend"
        && setting("RESEND_WEBHOOK_SECRET")
            .is_some_and(|v| standardwebhooks::Webhook::new(&v).is_err())
    {
        missing.push("Invalid RESEND_WEBHOOK_SECRET")
    }
    missing
}

#[derive(Serialize, Deserialize)]
struct Message {
    recipient: String,
    subject: String,
    body: String,
    from: String,
}

pub async fn enqueue(
    tx: &mut Transaction<'_>,
    user: i64,
    recipient: &str,
    purpose: &str,
    code: Option<&str>,
) -> laravel::Result<()> {
    if !problems().is_empty() || recipient.parse::<lettre::Address>().is_err() {
        // Optional alerts must never prevent an administrator from revoking access.
        if purpose == "access" {
            let id = random_token();
            let key = digest(&recipient.to_lowercase());
            let mode = driver();
            db::query!(tx, "INSERT INTO platform_mail(id,user_id,purpose,recipient_key,transport,state,error,expires_at)
                VALUES({id},{user},'access',{key},{mode},'failed','Check email configuration and recipient',now())").insert().await?;
            return Ok(());
        }
        return Err(laravel::abort(503));
    }
    let subject = match purpose {
        "access" => "Your account access changed",
        "invite" => "Set up your account",
        "verify" => "Verify your email",
        "reset" => "Reset your password",
        "replacement" => "Your authenticator was replaced",
        "lost" => "Account recovery started",
        "support" => "Complete your approved account recovery",
        "codes" => "Your recovery codes changed",
        "passkeys" => "Your passkeys changed",
        "linked" => "Your organization sign-in changed",
        "password" => "Your password changed",
        _ => "Account security changed",
    };
    let body = match code {
        Some(token) => format!(
            "Open {}/administration/claim and paste this one-time code within 30 minutes.\n\n{token}\n\nIf you did not request this, contact your administrator.",
            super::origin()?
        ),
        None => format!(
            "{subject}. If this was unexpected, contact your administrator immediately. Never share sign-in codes."
        ),
    };
    let message = Message {
        recipient: recipient.into(),
        subject: format!("Suitemod - {subject}"),
        body,
        from: setting("MAIL_FROM_ADDRESS").unwrap_or_default(),
    };
    let payload = laravel::crypt::encrypt(&message)?;
    let key = digest(&recipient.to_lowercase());
    let link = code.map(digest);
    let mode = driver();
    let id = random_token();
    db::query!(tx, "INSERT INTO platform_mail(id,user_id,purpose,recipient_key,link_digest,payload,transport,expires_at)
        VALUES({id},{user},{purpose},{key},{link},{payload},{mode},now()+CASE WHEN CAST({link} AS text) IS NULL THEN interval '1 day' ELSE interval '30 minutes' END)").insert().await?;
    if mode == "file" {
        // Local previews need no background service. A failure remains visible and retryable.
        tx.after_commit(|| async {
            let _ = drain(20).await;
            Ok(())
        })
        .await?;
    }
    Ok(())
}
pub async fn notice(tx: &mut Transaction<'_>, user: i64, purpose: &str) -> laravel::Result<()> {
    crate::notifications::publish(tx, user, purpose).await?;
    let email: Option<String> = db::query!(tx, "SELECT email FROM users WHERE id={user}")
        .scalar()
        .await?;
    enqueue(
        tx,
        user,
        &email.ok_or_else(|| laravel::abort(404))?,
        purpose,
        None,
    )
    .await
}

#[derive(db::FromRow)]
struct Job {
    id: String,
    payload: String,
    transport: String,
    attempts: i32,
}
async fn lease() -> laravel::Result<Option<Job>> {
    db::transaction(async |tx| {
        db::query!(tx, "UPDATE platform_mail m SET payload=NULL,state='cancelled',error='Expired or invalidated'
            WHERE payload IS NOT NULL AND (expires_at<=now() OR (link_digest IS NOT NULL AND NOT EXISTS(
              SELECT FROM platform_links l JOIN users u ON u.id=l.user_id
              WHERE l.user_id=m.user_id AND u.active AND u.email=l.recipient AND l.purpose=m.purpose AND l.digest=m.link_digest
              AND l.issued>now()-interval '30 minutes')))").update().await?;
        db::query!(tx, "UPDATE platform_mail m SET payload=NULL,state='suppressed',error='Delivery suppressed'
            WHERE payload IS NOT NULL AND EXISTS (SELECT FROM platform_suppression s WHERE s.recipient_key=m.recipient_key)").update().await?;
        let mode = driver();
        let jobs: Vec<Job> = db::query!(tx, "UPDATE platform_mail SET state='sending',attempts=attempts+1,due_at=now()+interval '2 minutes'
            WHERE id=(SELECT id FROM platform_mail WHERE payload IS NOT NULL AND due_at<=now() AND transport={mode}
            ORDER BY due_at,id LIMIT 1 FOR UPDATE SKIP LOCKED) RETURNING id,payload,transport,attempts").select_as().await?;
        Ok(jobs.into_iter().next())
    })
    .await
}

async fn drain(limit: usize) -> laravel::Result<()> {
    for _ in 0..limit {
        let Some(job) = lease().await? else { break };
        let outcome = match laravel::crypt::decrypt::<Message>(&job.payload) {
            Ok(message) => send(&job, &message).await,
            Err(_) => Outcome::Permanent("Unable to open message"),
        };
        let (state, remote, problem) = match outcome {
            Outcome::Sent(remote) => ("accepted", remote, None),
            Outcome::Transient if job.attempts < 6 => ("retry", None, Some("Temporary failure")),
            Outcome::Transient => ("failed", None, Some("Retries exhausted")),
            Outcome::Permanent(reason) => ("failed", None, Some(reason)),
        };
        let seconds = 15_i64 * 2_i64.pow(job.attempts.clamp(0, 6) as u32)
            + i64::from(rand::random::<u8>() % 15);
        let id = job.id;
        let attempts = job.attempts;
        db::transaction(async |tx| {
            db::query!(
                tx,
                "UPDATE platform_mail SET state={state},remote_id={remote},error={problem},
                due_at=now()+CAST({seconds} AS bigint)*interval '1 second',
                payload=CASE WHEN {state}='retry' THEN payload ELSE NULL END
                WHERE id={id} AND state='sending' AND attempts={attempts}"
            )
            .update()
            .await?;
            Ok(())
        })
        .await?;
    }
    Ok(())
}

/// Process pending account messages once. Set SUITEMOD_WORKER=continuous for a service.
#[laravel::console::command("accounts:deliver")]
async fn deliver(console: &mut Console) -> laravel::Result<()> {
    if !problems().is_empty() {
        console.error(problems().join(", "));
        return Err(laravel::abort(503));
    }
    let mut next_cleanup = tokio::time::Instant::now();
    loop {
        drain(100).await?;
        if tokio::time::Instant::now() >= next_cleanup {
            db::transaction(async |tx| {
                db::query!(tx,"DELETE FROM platform_operations WHERE created_at<now()-interval '30 days'").delete().await?;
                db::query!(tx,"DELETE FROM platform_notifications WHERE read_at<now()-interval '90 days'").delete().await?;
                db::query!(tx, "DELETE FROM platform_challenges WHERE expires_at<=now()").delete().await?;
                db::query!(tx, "DELETE FROM platform_recovery_requests WHERE expires_at<=now()").delete().await?;
                db::query!(tx, "DELETE FROM platform_attempts WHERE until_at<=now()").delete().await?;
                db::query!(tx, "DELETE FROM platform_mail_events WHERE received_at<now()-interval '30 days'").delete().await?;
                db::query!(tx, "DELETE FROM platform_mail WHERE created_at<now()-interval '30 days' AND payload IS NULL").delete().await?;
                Ok(())
            })
            .await?;
            next_cleanup = tokio::time::Instant::now() + Duration::from_secs(60);
        }
        if setting("SUITEMOD_WORKER").as_deref() != Some("continuous") {
            break;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    console.info("Delivery run complete. Check Email delivery for individual results.");
    Ok(())
}

pub async fn report(tx: &mut Transaction<'_>) -> laravel::Result<Value> {
    let rows: String = db::query!(tx, "SELECT COALESCE(json_agg(t),'[]')::text FROM (
        SELECT m.id,m.user_id,u.name,m.purpose,m.state,
        CASE WHEN m.payload IS NOT NULL AND m.due_at < now()-interval '5 minutes' THEN 'Overdue. Check the delivery worker.' ELSE m.error END AS error,m.attempts,m.transport,
        to_char(m.created_at AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI') AS created,
        m.purpose IN ('invite','verify','reset') AND NOT EXISTS(SELECT FROM platform_suppression WHERE recipient_key=m.recipient_key) AND EXISTS(SELECT FROM platform_links WHERE digest=m.link_digest AND issued<now()-interval '60 seconds') AS resend
        FROM platform_mail m JOIN users u ON u.id=m.user_id ORDER BY m.created_at DESC LIMIT 100
    ) t")
        .scalar()
        .await?
        .unwrap_or_default();
    Ok(
        json!({"driver":driver(),"problems":problems(),"webhook":setting("RESEND_WEBHOOK_SECRET").is_some(),"messages":serde_json::from_str::<Value>(&rows).map_err(|_|laravel::abort(500))?}),
    )
}

pub async fn webhook(req: Request) -> laravel::Result<&'static str> {
    use http_body_util::{BodyExt, Limited};
    let secret = setting("RESEND_WEBHOOK_SECRET")
        .filter(|_| driver() == "resend")
        .ok_or_else(|| laravel::abort(404))?;
    let (parts, body) = req.into_http().into_parts();
    let bytes = Limited::new(body, 262144)
        .collect()
        .await
        .map_err(|_| laravel::abort(413))?
        .to_bytes();
    let headers = signed_headers(&parts.headers)?;
    standardwebhooks::Webhook::new(&secret)
        .map_err(|_| laravel::abort(503))?
        .verify(&bytes, &headers)
        .map_err(|_| laravel::abort(403))?;
    let event = headers[standardwebhooks::HEADER_WEBHOOK_ID]
        .to_str()
        .map_err(|_| laravel::abort(403))?;
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| laravel::abort(422))?;
    let state = match data["type"].as_str() {
        Some("email.delivered") => "delivered",
        Some("email.bounced") => "bounced",
        Some("email.complained") => "complained",
        Some("email.failed") => "failed",
        _ => return Ok("ignored"),
    };
    let remote = data["data"]["email_id"]
        .as_str()
        .ok_or_else(|| laravel::abort(422))?;
    db::transaction(async |tx| {
        if db::query!(
            tx,
            "INSERT INTO platform_mail_events(id) VALUES({event}) ON CONFLICT DO NOTHING"
        )
        .update()
        .await?
            == 0
        {
            return Ok(());
        }
        let key: Option<String> = db::query!(
            tx,
            "SELECT recipient_key FROM platform_mail WHERE remote_id={remote} AND
            transport='resend' FOR UPDATE"
        )
        .scalar()
        .await?;
        let Some(key) = key else {
            return Err(laravel::abort(409));
        };
        db::query!(
            tx,
            "UPDATE platform_mail SET state={state} WHERE remote_id={remote} AND state NOT IN
            ('complained','bounced')"
        )
        .update()
        .await?;
        if state == "complained"
            || state == "bounced" && data["data"]["bounce"]["type"] == "Permanent"
        {
            db::query!(
                tx,
                "INSERT INTO platform_suppression VALUES({key},{state}) ON CONFLICT DO NOTHING"
            )
            .insert()
            .await?;
        }
        Ok(())
    })
    .await?;
    Ok("ok")
}

#[derive(Deserialize, laravel::validation::Validate)]
#[validate(authenticated)]
pub struct Resend {
    #[validate(required)]
    id: String,
    from_profile: Option<String>,
}
pub async fn resend(
    actor: laravel::auth::Authenticated<super::User>,
    laravel::validation::Valid(input): laravel::validation::Valid<Resend>,
) -> laravel::Result<laravel::http::Redirect> {
    let user = actor.id;
    let message = input.id;
    let target=db::transaction(async |tx| {
        if !super::authorize(tx, user).await?.root {
            return Err(laravel::abort(403));
        }
        #[derive(db::FromRow)]
        struct Link {
            user_id: i64,
            purpose: String,
        }
        let items: Vec<Link> = db::query!(tx, "SELECT l.user_id,l.purpose FROM platform_mail m JOIN platform_links l ON l.digest=m.link_digest
           JOIN users u ON l.user_id=u.id WHERE m.id={message} AND u.active AND u.email=l.recipient AND l.purpose IN ('invite','verify','reset') AND l.issued<now()-interval '60 seconds'
           AND NOT EXISTS(SELECT FROM platform_suppression WHERE recipient_key=m.recipient_key) FOR UPDATE OF u,l").select_as().await?;
        let link = items.first().ok_or_else(|| laravel::abort(409))?;
        let profile=input.from_profile.as_deref()==Some("yes");
        if profile && link.purpose!="invite"{return Err(laravel::abort(422))}
        super::issue(tx, link.user_id, &link.purpose).await?;
        super::history::record(
            tx,
            user,
            Some(link.user_id),
            "Reissued account email",
            json!({"kind":"security"}),
        )
        .await?;
        Ok(profile.then_some(link.user_id))
    })
    .await?;
    Ok(laravel::http::Redirect::to(target.map_or_else(
        || "/administration/delivery".into(),
        |id| format!("/administration/users/{id}/view"),
    )))
}

pub async fn invitation(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<Value> {
    let data: Option<String> = db::query!(
        tx,
        "SELECT json_build_object('id',m.id,'state',m.state,
        'expired',l.issued<=now()-interval '30 minutes',
        'resend',l.issued<now()-interval '60 seconds' AND NOT EXISTS(
            SELECT FROM platform_suppression WHERE recipient_key=m.recipient_key))::text
        FROM platform_links l JOIN users u ON u.id=l.user_id
        JOIN platform_mail m ON m.link_digest=l.digest AND m.user_id=l.user_id
        WHERE l.purpose='invite' AND l.user_id={id} AND l.recipient=u.email AND u.active"
    )
    .scalar()
    .await?;
    serde_json::from_str(data.as_deref().unwrap_or("null")).map_err(|_| laravel::abort(500))
}

// Resend uses Svix names for Standard Webhooks. The deduplication key must
// come from the very same headers used to verify the unmodified request body.
fn signed_headers(
    source: &reqwest::header::HeaderMap,
) -> laravel::Result<reqwest::header::HeaderMap> {
    use standardwebhooks::{HEADER_WEBHOOK_ID, HEADER_WEBHOOK_SIGNATURE, HEADER_WEBHOOK_TIMESTAMP};
    let mut headers = reqwest::header::HeaderMap::new();
    for (name, canonical) in [
        ("svix-id", HEADER_WEBHOOK_ID),
        ("svix-timestamp", HEADER_WEBHOOK_TIMESTAMP),
        ("svix-signature", HEADER_WEBHOOK_SIGNATURE),
    ] {
        let mut values = source.get_all(name).iter();
        let value = values.next().ok_or_else(|| laravel::abort(403))?;
        if value.is_empty() || values.next().is_some() || source.contains_key(canonical) {
            return Err(laravel::abort(403));
        }
        headers.insert(canonical, value.clone());
    }
    Ok(headers)
}
