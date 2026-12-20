//! Session handling stays in the framework. PostgreSQL holds link digests,
//! replay counters and explicitly provisioned external subject mappings.
use crate::{
    administration::{account as authorize, history},
    identity::User,
};
use laravel::{
    auth::{Auth, Authenticated},
    db::{self, Transaction},
    http::{IntoResponse, Redirect, Request, Response},
    session::Session,
    validation::{Valid, Validate},
    view::{View, data, view},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
mod challenge;
pub mod delivery;
pub mod oidc;
pub mod passkeys;
pub mod recovery;
pub mod settings;
pub mod signin;
use subtle::ConstantTimeEq;
use totp_rs::{Builder, Secret};

pub fn random_token() -> String {
    let bytes: [u8; 32] = rand::random();
    hex::encode(Sha256::digest(bytes))
}

pub async fn status(tx: &mut Transaction<'_>, id: i64, session: &str) -> laravel::Result<Value> {
    let minutes = env::var("SESSION_LIFETIME")
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(120);
    let available = passkeys::enabled();
    let data: String = db::query!(tx, "SELECT json_build_object(
      'verified',i.verified_at IS NOT NULL,'emailAccess',COALESCE(i.email_access,false),'email',u.email,'mfa',i.otp IS NOT NULL,
      'external',i.external_subject IS NOT NULL OR EXISTS(SELECT FROM platform_identities WHERE user_id={id}),
      'only',EXISTS(SELECT FROM platform_identities WHERE user_id={id} AND sso_only),
      'remaining',(SELECT count(*) FROM platform_recovery WHERE user_id={id} AND NOT emergency),
      'available',{available},'keys',ARRAY(SELECT json_build_object('id',id,'label',label,'used',to_char(last_used AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI')) FROM platform_passkeys WHERE user_id={id} ORDER BY created_at),
      'sessions',ARRAY(SELECT json_build_object('current',id={session},'agent',left(user_agent,140),
        'seen',to_char(last_activity,'YYYY-MM-DD HH24:MI'))
        FROM sessions WHERE user_id={id} AND last_activity>(now() AT TIME ZONE 'UTC')-CAST({minutes} AS bigint)*interval '1 minute' ORDER BY last_activity DESC LIMIT 50))
        ::text FROM users u LEFT JOIN platform_identity i ON i.user_id=u.id WHERE u.id={id}")
        .scalar()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    serde_json::from_str(&data).map_err(|_| laravel::abort(500))
}
pub async fn invalidate(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<()> {
    revoke_sessions(tx, id).await?;
    db::query!(tx, "DELETE FROM platform_links WHERE user_id={id}")
        .delete()
        .await?;
    Ok(())
}
pub async fn revoke_sessions(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<()> {
    db::query!(tx, "DELETE FROM sessions WHERE user_id={id}")
        .delete()
        .await?;

    db::query!(tx, "DELETE FROM platform_challenges WHERE user_id={id}")
        .delete()
        .await?;
    db::query!(
        tx,
        "DELETE FROM platform_recovery_requests WHERE user_id={id} OR requested_by={id}"
    )
    .delete()
    .await?;
    Ok(())
}
pub async fn clear_email(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<()> {
    delivery::notice(tx, id, "address").await?;
    invalidate(tx, id).await?;
    db::query!(
        tx,
        "UPDATE platform_identity SET verified_at=NULL,email_access=false WHERE user_id={id}"
    )
    .update()
    .await?;
    Ok(())
}

fn digest(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
fn origin() -> laravel::Result<String> {
    let url = env::var("APP_URL")
        .ok()
        .and_then(|s| reqwest::Url::parse(&s).ok())
        .ok_or_else(|| laravel::abort(503))?;
    if !(url.scheme() == "https"
        || cfg!(feature = "fixtures")
            && url.scheme() == "http"
            && matches!(url.host_str(), Some("127.0.0.1" | "localhost")))
        || url.as_str() != format!("{}/", url.origin().ascii_serialization())
    {
        return Err(laravel::abort(503));
    }
    Ok(url.origin().ascii_serialization())
}
pub async fn issue(tx: &mut Transaction<'_>, id: i64, purpose: &str) -> laravel::Result<()> {
    if !recovery::local(tx, id).await? && purpose != "verify" {
        return Err(laravel::abort(403));
    }
    let address: Option<String> = db::query!(
        tx,
        "SELECT email FROM users WHERE id={id} AND active FOR UPDATE"
    )
    .scalar()
    .await?;
    let Some(address) = address else {
        return Err(laravel::abort(422));
    };
    let token = random_token();
    let digest = hex::encode(Sha256::digest(token.as_bytes()));
    let written = db::query!(tx, "INSERT INTO platform_links(user_id,purpose,digest,recipient) VALUES({id},{purpose},{digest},{address})
        ON CONFLICT(user_id,purpose) DO UPDATE SET digest=EXCLUDED.digest,recipient=EXCLUDED.recipient,issued=now()
        WHERE platform_links.issued < now()-interval '60 seconds'").update().await?;
    if written > 0 {
        delivery::enqueue(tx, id, &address, purpose, Some(&token)).await?;
    }
    Ok(())
}
fn step(secret: &str, code: &str) -> Option<i64> {
    let key = Secret::try_from_base32(secret).ok()?;
    let otp = Builder::new().with_secret(key).build().ok()?;
    otp.check_current(code.trim()).map(|n| n as i64)
}
pub async fn check_login(id: i64, code: &str) -> laravel::Result<()> {
    let valid = db::transaction(async |tx| {
        if !recovery::local(tx, id).await? {
            return Err(laravel::abort(403));
        }
        consume_factor(tx, id, code, cfg!(feature = "fixtures")).await
    })
    .await?;
    if valid {
        Ok(())
    } else {
        Err(laravel::abort(403))
    }
}
async fn consume_factor(
    tx: &mut Transaction<'_>,
    id: i64,
    code: &str,
    allow_demo: bool,
) -> laravel::Result<bool> {
    authorize(tx, id).await?;
    if db::query!(
        tx,
        "SELECT recovering FROM platform_identity WHERE user_id={id}"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false)
    {
        return Ok(false);
    }
    let secret: Option<String> = db::query!(
        tx,
        "SELECT otp FROM platform_identity WHERE user_id={id} AND otp IS NOT NULL FOR UPDATE"
    )
    .scalar()
    .await?;
    let Some(encrypted) = secret else {
        return Ok(allow_demo);
    };
    let Some(n) = step(&laravel::crypt::decrypt_string(&encrypted)?, code) else {
        db::query!(
            tx,
            "UPDATE platform_identity SET attempts=CASE WHEN attempted_at < now()-interval '5
            minutes' THEN 1 ELSE attempts+1 END,attempted_at=now() WHERE user_id={id}"
        )
        .update()
        .await?;
        return Ok(false);
    };
    Ok(db::query!(
        tx,
        "UPDATE platform_identity SET last_step={n},attempts=0 WHERE user_id={id} AND
            (last_step IS NULL OR last_step<{n}) AND (attempts<6 OR attempted_at <
            now()-interval '5 minutes')"
    )
    .update()
    .await?
        == 1)
}
#[derive(Deserialize, Validate)]
#[validate(anyone)]
pub struct Recovery {
    #[validate(required, email)]
    email: String,
}
pub async fn recover(Valid(form): Valid<Recovery>) -> laravel::Result<Redirect> {
    let email = form.email.trim().to_lowercase();
    let start = tokio::time::Instant::now();
    if challenge::limit("reset", &email, 4).await? {
        db::transaction(async |tx| {
            let id: Option<i64> = db::query!(tx, "SELECT id FROM users WHERE active AND lower(email)={email} FOR UPDATE").scalar().await?;
            if let Some(id) = id
                && recovery::local(tx, id).await?
            {
                let purpose: Option<String> = db::query!(tx, "SELECT CASE
                    WHEN EXISTS(SELECT FROM platform_identity WHERE user_id={id} AND verified_at IS NOT NULL AND NOT recovering) THEN 'reset'
                    WHEN EXISTS(SELECT FROM platform_links WHERE user_id={id} AND purpose='invite' AND issued<=now()-interval '30 minutes') THEN 'invite'
                    ELSE 'none' END").scalar().await?;
                if let Some(kind @ ("invite" | "reset")) = purpose.as_deref() {
                    issue(tx, id, kind).await?;
                }
            }
            Ok(())
        })
        .await?;
    }
    tokio::time::sleep_until(start + std::time::Duration::from_millis(300)).await;
    Ok(Redirect::to("/administration/claim"))
}
pub async fn verify(user: Authenticated<User>) -> laravel::Result<Redirect> {
    db::transaction(async |tx| {
        authorize(tx, user.id).await?;
        issue(tx, user.id, "verify").await
    })
    .await?;
    Ok(Redirect::to("/administration/claim"))
}
pub async fn form(session: Session, req: Request) -> laravel::Result<View> {
    let mode = req.uri().path().rsplit('/').next().unwrap_or("");
    let key = Secret::generate().to_base32();
    if mode == "claim" || mode == "enroll" {
        session.put("account_setup", laravel::crypt::encrypt_string(&key)?);
    }
    let target = req
        .uri()
        .query()
        .unwrap_or("")
        .strip_prefix("key=")
        .unwrap_or("");
    Ok(view(
        "account",
        data! {mode=>mode,key=>key,target=>target,demo=>cfg!(feature="fixtures")},
    )
    .with_header("cache-control", "no-store"))
}
#[derive(Deserialize, Validate)]
#[validate(anyone)]
pub struct Claim {
    #[validate(required)]
    token: String,
    password: Option<String>,
    code: Option<String>,
}
pub async fn claim(session: Session, Valid(input): Valid<Claim>) -> laravel::Result<Response> {
    let digest = hex::encode(Sha256::digest(input.token.trim().as_bytes()));
    let kit = db::transaction(async |tx| {
        #[derive(db::FromRow)]
        struct Link {
            user_id: i64,
            purpose: String,
            has_mfa: bool,
        }
        let links: Vec<Link> = db::query!(tx, "SELECT l.user_id,l.purpose,i.otp IS NOT NULL AS has_mfa FROM platform_links l JOIN
            users u ON u.id=l.user_id LEFT JOIN platform_identity i ON i.user_id=u.id WHERE
            digest={digest} AND l.recipient=u.email AND u.active AND issued>now()-interval '30
            minutes' FOR UPDATE OF u,l").select_as().await?;
        let link = links.first().ok_or_else(|| laravel::abort(422))?;
        let id = link.user_id;
        let mut kit = None;
        if link.purpose != "verify" {
            if !recovery::local(tx, id).await? {
                return Err(laravel::abort(403));
            }
            if matches!(link.purpose.as_str(), "support" | "emergency")
                && db::query!(tx, "UPDATE platform_identity SET otp=NULL,recovering=false,attempts=0 WHERE user_id={id}
            AND recovering").update().await? != 1
            {
                return Err(laravel::abort(403));
            }
            let pw = input.password.unwrap_or_default();
            if !(12..=128).contains(&pw.len()) {
                return Err(laravel::abort(422));
            }
            if !link.has_mfa && link.purpose == "invite"
                || matches!(link.purpose.as_str(), "support" | "emergency")
            {
                enroll_key(tx, id, &session, input.code.as_deref().unwrap_or("")).await?;
                kit = Some(recovery::generate(tx, id).await?);
            } else {
                delivery::notice(tx, id, "password").await?;
            }
            let hash = laravel::hash::make(pw).await?;
            let hash = hash.as_str();
            db::query!(tx, "UPDATE users SET password={hash},remember_token=NULL WHERE id={id}").update().await?;
        }
        db::query!(tx, "INSERT INTO platform_identity(user_id,verified_at) VALUES({id},now()) ON
            CONFLICT(user_id) DO UPDATE SET verified_at=now()").insert().await?;
        invalidate(tx, id).await?;
        history::record(
            tx,
            id,
            Some(id),
            "Confirmed account email",
            json!({"kind":link.purpose}),
        )
        .await?;
        Ok(kit)
    })
    .await?;
    session.invalidate()?;
    Ok(match kit {
        Some(kit) => kit.show().into_response(),
        None => Redirect::to("/administration/login").into_response(),
    })
}
async fn enroll_key(
    tx: &mut Transaction<'_>,
    id: i64,
    session: &Session,
    code: &str,
) -> laravel::Result<()> {
    let key: String = session
        .get("account_setup")
        .ok_or_else(|| laravel::abort(422))?;
    let n =
        step(&laravel::crypt::decrypt_string(&key)?, code).ok_or_else(|| laravel::abort(422))?;
    let changed = db::query!(
        tx,
        "INSERT INTO platform_identity(user_id,otp,last_step) VALUES({id},{key},{n}) ON
            CONFLICT(user_id) DO UPDATE SET otp=EXCLUDED.otp,last_step=EXCLUDED.last_step WHERE
            platform_identity.otp IS NULL"
    )
    .update()
    .await?;
    if changed == 0 {
        return Err(laravel::abort(409));
    }
    Ok(())
}
#[derive(Deserialize, Validate)]
#[validate(authenticated)]
pub struct Enrollment {
    #[validate(required)]
    password: laravel::hash::Password,
    #[validate(required)]
    code: String,
}
pub async fn enroll(
    user: Authenticated<User>,
    auth: Auth<User>,
    session: Session,
    Valid(input): Valid<Enrollment>,
) -> laravel::Result<View> {
    if !auth.check_password(&input.password).await? {
        return Err(laravel::abort(403));
    }
    let kit = db::transaction(async |tx| {
        authorize(tx, user.id).await?;
        if !recovery::local(tx, user.id).await? {
            return Err(laravel::abort(403));
        }
        enroll_key(tx, user.id, &session, &input.code).await?;
        invalidate(tx, user.id).await?;
        history::record(
            tx,
            user.id,
            Some(user.id),
            "Enabled authenticator",
            json!({"kind":"security"}),
        )
        .await?;
        crate::notifications::publish(tx, user.id, "enrolled").await?;
        recovery::generate(tx, user.id).await
    })
    .await?;
    auth.logout_current_device().await?;
    Ok(kit.show())
}

// A trusted gateway must replace both headers, enforce MFA and validate
// its configured issuer. Never match an unprovisioned account by email.
pub async fn external(auth: Auth<User>, req: Request) -> laravel::Result<Redirect> {
    let key = env::var("SUITEMOD_GATEWAY_KEY").map_err(|_| laravel::abort(404))?;
    let header = |name: &str| {
        req.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    let subject = header("x-suitemod-subject");
    if key.len() < 32
        || subject.is_empty()
        || !bool::from(
            key.as_bytes()
                .ct_eq(header("x-suitemod-gateway").as_bytes()),
        )
    {
        return Err(laravel::abort(403));
    }
    let id = db::transaction(async |tx| {
        let id: i64 = db::query!(
            tx,
            "SELECT user_id FROM platform_identity WHERE external_subject={subject}"
        )
        .scalar()
        .await?
        .ok_or_else(|| laravel::abort(403))?;
        if !recovery::local(tx, id).await?
            || db::query!(
                tx,
                "SELECT recovering FROM platform_identity WHERE user_id={id}"
            )
            .scalar::<bool>()
            .await?
            .unwrap_or(true)
        {
            return Err(laravel::abort(403));
        }
        authorize(tx, id).await?;
        Ok(id)
    })
    .await?;
    let user = User::query().find_or_fail(id).await?;
    auth.login(&user).await?;
    Ok(Redirect::to("/administration/home"))
}
