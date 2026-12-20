//! A recovery challenge grants exactly one operation. It never creates a login.
use super::*;
use laravel::hash::Password;

pub(super) async fn local(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<bool> {
    Ok(db::query!(tx, "SELECT active AND NOT EXISTS(SELECT FROM platform_identities WHERE user_id={id} AND sso_only)
       FROM users WHERE id={id} FOR UPDATE").scalar().await?.unwrap_or(false))
}

pub(super) async fn fresh(
    auth: &Auth<User>,
    user: i64,
    password: &Password,
    code: &str,
) -> laravel::Result<()> {
    if !challenge::limit("proof", &user.to_string(), 8).await?
        || !auth.check_password(password).await?
    {
        return Err(laravel::abort(403));
    }
    check_login(user, code).await
}
fn printable() -> String {
    let token = hex::encode(rand::random::<[u8; 16]>());
    format!(
        "{}-{}-{}-{}",
        &token[..8],
        &token[8..16],
        &token[16..24],
        &token[24..]
    )
}

pub(super) struct Kit {
    codes: Vec<String>,
    offline: Option<String>,
}
impl Kit {
    pub fn show(self) -> View {
        view("kit", data! {codes=>self.codes,offline=>self.offline})
            .with_header("cache-control", "private, no-store")
            .with_header("referrer-policy", "no-referrer")
    }
}
pub(super) async fn generate(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<Kit> {
    let root = crate::administration::authority::protected(tx, id).await?;
    db::query!(tx, "DELETE FROM platform_recovery WHERE user_id={id}")
        .delete()
        .await?;
    let codes: Vec<_> = (0..10).map(|_| printable()).collect();
    let offline = root.then(printable);
    for code in codes.iter().chain(&offline) {
        let emergency = offline.as_ref() == Some(code);
        let hash = digest(code);
        db::query!(
            tx,
            "INSERT INTO platform_recovery VALUES({id},{hash},{emergency})"
        )
        .insert()
        .await?;
    }
    Ok(Kit { codes, offline })
}
#[derive(Deserialize, Validate)]
#[validate(authenticated)]
pub struct Proof {
    #[validate(required)]
    pub password: Password,
    pub code: Option<String>,
    pub target: Option<String>,
}
pub async fn codes(
    user: Authenticated<User>,
    auth: Auth<User>,
    Valid(form): Valid<Proof>,
) -> laravel::Result<View> {
    let id = user.id;
    fresh(
        &auth,
        id,
        &form.password,
        form.code.as_deref().unwrap_or(""),
    )
    .await?;
    let kit = db::transaction(async |tx| {
        if !local(tx, id).await?
            || !db::query!(tx, "SELECT otp IS NOT NULL AND NOT recovering FROM platform_identity WHERE user_id={id}")
                .scalar::<bool>()
                .await?
                .unwrap_or(false)
        {
            return Err(laravel::abort(403));
        }
        delivery::notice(tx, id, "codes").await?;
        history::record(
            tx,
            id,
            Some(id),
            "Regenerated recovery codes",
            json!({"kind":"security"}),
        )
        .await?;
        generate(tx, id).await
    })
    .await?;
    Ok(kit.show())
}

async fn suspend(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<()> {
    invalidate(tx, id).await?;
    db::query!(
        tx,
        "UPDATE platform_identity SET recovering=true WHERE user_id={id}"
    )
    .update()
    .await?;
    db::query!(tx, "UPDATE users SET remember_token=NULL WHERE id={id}")
        .update()
        .await?;
    db::query!(tx, "DELETE FROM platform_passkeys WHERE user_id={id}")
        .delete()
        .await?;
    delivery::notice(tx, id, "lost").await
}
async fn begin(
    tx: &mut Transaction<'_>,
    session: &Session,
    id: i64,
    lost: bool,
) -> laravel::Result<View> {
    let key = Secret::generate().to_base32();
    challenge::store(tx, session, Some(id), "replacement", &(&key, lost)).await?;
    Ok(view("account", data! {mode=>"finish",key=>key}).with_header("cache-control", "no-store"))
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
pub struct Lost {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[validate(required)]
    recovery: String,
}
pub async fn lost(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<Lost>,
) -> laravel::Result<View> {
    if !challenge::limit("lost", &form.email, 6).await? {
        return Err(laravel::abort(429));
    }
    let user = auth
        .validate(&form.email, &form.password)
        .await?
        .ok_or_else(|| laravel::abort(403))?;
    let id = user.id;
    let hash = digest(&form.recovery.trim().to_ascii_lowercase());
    session.invalidate()?;
    db::transaction(async |tx| {
        let password = user.password.as_str();
        if !local(tx, id).await? || db::query!(tx, "DELETE FROM platform_recovery WHERE user_id={id} AND digest={hash} AND NOT emergency
            AND EXISTS(SELECT FROM users WHERE id={id} AND password={password})").delete().await? != 1 {
            return Err(laravel::abort(403));
        }
        suspend(tx, id).await?;
        history::record(
            tx,
            id,
            Some(id),
            "Started lost authenticator recovery",
            json!({"kind":"security"}),
        )
        .await?;
        begin(tx, &session, id, true).await
    })
    .await
}
pub async fn replace(
    user: Authenticated<User>,
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<Proof>,
) -> laravel::Result<View> {
    let id = user.id;
    fresh(
        &auth,
        id,
        &form.password,
        form.code.as_deref().unwrap_or(""),
    )
    .await?;
    db::transaction(async |tx| begin(tx, &session, id, false).await).await
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
pub struct Confirmation {
    #[validate(required)]
    code: String,
}
pub async fn finish(session: Session, Valid(form): Valid<Confirmation>) -> laravel::Result<View> {
    let (who, (key, lost)) = challenge::take::<(String, bool)>(&session, "replacement").await?;
    let id = who.ok_or_else(|| laravel::abort(403))?;
    let n = step(&key, &form.code).ok_or_else(|| laravel::abort(422))?;
    let secret = laravel::crypt::encrypt_string(&key)?;
    let kit = db::transaction(async |tx| {
        if !local(tx, id).await? || db::query!(tx, "UPDATE platform_identity SET otp={secret},last_step={n},attempts=0,recovering=false
            WHERE user_id={id} AND recovering={lost}").update().await? != 1 {
            return Err(laravel::abort(403));
        }
        invalidate(tx, id).await?;
        delivery::notice(tx, id, "replacement").await?;
        history::record(
            tx,
            id,
            Some(id),
            "Replaced authenticator",
            json!({"kind":"security"}),
        )
        .await?;
        generate(tx, id).await
    })
    .await?;
    session.invalidate()?;
    Ok(kit.show())
}

// Only independently delegated recovery officers can approve after an offline check.
pub async fn assist(
    user: Authenticated<User>,
    auth: Auth<User>,
    Valid(form): Valid<Proof>,
) -> laravel::Result<View> {
    let actor = user.id;
    fresh(
        &auth,
        actor,
        &form.password,
        form.code.as_deref().unwrap_or(""),
    )
    .await?;
    let email = form.target.unwrap_or_default().trim().to_lowercase();
    let complete = db::transaction(async |tx| {
        let id: i64 = db::query!(
            tx,
            "SELECT u.id FROM users u JOIN platform_identity i ON i.user_id=u.id WHERE
            lower(u.email)={email} AND i.verified_at IS NOT NULL AND i.otp IS NOT NULL FOR
            UPDATE OF u"
        )
        .scalar()
        .await?
        .ok_or_else(|| laravel::abort(422))?;
        if actor == id
            || !local(tx, id).await?
            || !authorize(tx, actor).await?.can("recovery")
            || crate::administration::authority::protected(tx, id).await?
        {
            return Err(laravel::abort(403));
        }
        let previous: Option<i64> = db::query!(
            tx,
            "SELECT requested_by FROM platform_recovery_requests WHERE user_id={id} AND
            expires_at>now()"
        )
        .scalar()
        .await?;
        if let Some(other) = previous {
            if other == actor || !authorize(tx, other).await?.can("recovery") {
                return Err(laravel::abort(403));
            }
            suspend(tx, id).await?;
            db::query!(tx, "DELETE FROM platform_recovery WHERE user_id={id}")
                .delete()
                .await?;
            issue(tx, id, "support").await?;
        } else {
            db::query!(
                tx,
                "INSERT INTO platform_recovery_requests VALUES({id},{actor},now()+interval '30
            minutes') ON CONFLICT(user_id) DO UPDATE SET
            requested_by={actor},expires_at=EXCLUDED.expires_at"
            )
            .insert()
            .await?;
        }
        history::record(
            tx,
            actor,
            Some(id),
            "Approved assisted recovery",
            json!({"kind":"security","second":previous.is_some()}),
        )
        .await?;
        Ok(previous.is_some())
    })
    .await?;
    Ok(view("account", data! {mode=>"approved",complete=>complete})
        .with_header("cache-control", "no-store"))
}

/// Read the protected administrator's offline recovery key from standard input.
#[laravel::console::command("accounts:emergency")]
async fn emergency(console: &mut laravel::console::Console) -> laravel::Result<()> {
    let mut input = String::new();
    std::io::stdin()
        .read_line(&mut input)
        .map_err(|_| laravel::abort(422))?;
    let hash = digest(input.trim());
    let token = random_token();
    let key = digest(&token);
    db::transaction(async |tx| {
        let id: i64 = db::query!(
            tx,
            "SELECT user_id FROM platform_recovery WHERE digest={hash} AND emergency"
        )
        .scalar()
        .await?
        .ok_or_else(|| laravel::abort(403))?;
        if !local(tx, id).await?
            || !authorize(tx, id).await?.root
            || db::query!(
                tx,
                "DELETE FROM platform_recovery WHERE digest={hash} AND emergency"
            )
            .delete()
            .await?
                != 1
        {
            return Err(laravel::abort(403));
        }
        suspend(tx, id).await?;
        db::query!(
            tx,
            "INSERT INTO platform_links(user_id,purpose,digest,recipient) SELECT
            {id},'emergency',{key},email FROM users WHERE id={id}"
        )
        .insert()
        .await?;
        history::record(
            tx,
            id,
            Some(id),
            "Activated offline administrator recovery",
            json!({"kind":"security"}),
        )
        .await
    })
    .await?;
    console.info("Use this one-time code privately at /administration/claim within 30 minutes.");
    console.info(token);
    Ok(())
}
