//! WebAuthn state never leaves the server. Enrollment and removal require fresh proof.
use super::*;
use laravel::http::Json;
use webauthn_rs::prelude::{
    Passkey, PasskeyAuthentication, PasskeyRegistration, Webauthn, WebauthnBuilder,
};

fn invalid<T>(_: T) -> laravel::Error {
    laravel::abort(422)
}
fn webauthn() -> laravel::Result<Webauthn> {
    let url = reqwest::Url::parse(&origin()?).map_err(invalid)?;
    let host = url.domain().ok_or_else(|| laravel::abort(503))?;
    WebauthnBuilder::new(host, &url)
        .and_then(|builder| builder.rp_name("Suitemod").build())
        .map_err(invalid)
}
pub fn enabled() -> bool {
    delivery::setting("SUITEMOD_PASSKEYS").as_deref() != Some("off") && webauthn().is_ok()
}
async fn eligible(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<()> {
    if !enabled() || !recovery::local(tx, id).await? {
        return Err(laravel::abort(403));
    }
    authorize(tx, id).await?;
    if db::query!(
        tx,
        "SELECT recovering FROM platform_identity WHERE user_id={id}"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false)
    {
        return Err(laravel::abort(403));
    }
    Ok(())
}

async fn keys(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<Vec<Passkey>> {
    let raw: String = db::query!(
        tx,
        "SELECT COALESCE(json_agg(credential),'[]')::text FROM platform_passkeys WHERE user_id={id}"
    )
    .scalar()
    .await?
    .ok_or_else(|| laravel::abort(500))?;
    serde_json::from_str(&raw).map_err(invalid)
}
#[derive(Deserialize, Validate)]
#[validate(authenticated)]
pub struct Registration {
    #[validate(required)]
    password: laravel::hash::Password,
    code: Option<String>,
    #[validate(required)]
    label: String,
}

pub async fn register(
    user: Authenticated<User>,
    auth: Auth<User>,
    session: Session,
    Valid(input): Valid<Registration>,
) -> laravel::Result<Json<Value>> {
    let id = user.id;
    let label = input.label.trim();
    if label.is_empty() || label.len() > 60 {
        return Err(laravel::abort(422));
    }
    recovery::fresh(
        &auth,
        id,
        &input.password,
        input.code.as_deref().unwrap_or(""),
    )
    .await?;
    db::transaction(async |tx| {
        eligible(tx, id).await?;
        db::query!(
            tx,
            "INSERT INTO platform_identity(user_id) VALUES({id}) ON CONFLICT DO NOTHING"
        )
        .insert()
        .await?;
        let handle: String = db::query!(
            tx,
            "SELECT handle::text FROM platform_identity WHERE user_id={id}"
        )
        .scalar()
        .await?
        .ok_or_else(|| laravel::abort(403))?;
        let exclude = keys(tx, id)
            .await?
            .into_iter()
            .map(|k| k.cred_id().clone())
            .collect();
        let (options, state) = webauthn()?
            .start_passkey_registration(
                uuid::Uuid::parse_str(&handle).map_err(invalid)?,
                &user.email,
                &user.name,
                Some(exclude),
            )
            .map_err(invalid)?;
        challenge::store(tx, &session, Some(id), "register", &(label, state)).await?;
        Ok(Json(json!(options)))
    })
    .await
}
#[derive(Deserialize, Validate)]
#[validate(authenticated)]
pub struct Created {
    credential: Value,
}
pub async fn save(
    user: Authenticated<User>,
    session: Session,
    Json(form): Json<Created>,
) -> laravel::Result<&'static str> {
    let id = user.id;
    let (owner, (label, state)) =
        challenge::take::<(String, PasskeyRegistration)>(&session, "register").await?;
    if owner != Some(id) {
        return Err(laravel::abort(403));
    }
    let key = webauthn()?
        .finish_passkey_registration(
            &serde_json::from_value(form.credential).map_err(invalid)?,
            &state,
        )
        .map_err(invalid)?;
    let fingerprint = hex::encode(Sha256::digest(key.cred_id().as_slice()));
    let value = json!(key).to_string();
    db::transaction(async |tx| {
        eligible(tx, id).await?;
        if db::query!(
            tx,
            "INSERT INTO platform_passkeys(id,user_id,label,credential) SELECT
            {fingerprint},{id},{label},CAST({value} AS jsonb) WHERE (SELECT count(*) FROM
            platform_passkeys WHERE user_id={id})<10 ON CONFLICT DO NOTHING"
        )
        .update()
        .await?
            != 1
        {
            return Err(laravel::abort(409));
        }
        changed(tx, id, "Added passkey").await
    })
    .await?;
    Ok("saved")
}
async fn changed(tx: &mut Transaction<'_>, id: i64, action: &str) -> laravel::Result<()> {
    delivery::notice(tx, id, "passkeys").await?;
    history::record(tx, id, Some(id), action, json!({"kind":"security"})).await
}
pub async fn remove(
    user: Authenticated<User>,
    auth: Auth<User>,
    Valid(input): Valid<recovery::Proof>,
) -> laravel::Result<Redirect> {
    let id = user.id;
    recovery::fresh(
        &auth,
        id,
        &input.password,
        input.code.as_deref().unwrap_or(""),
    )
    .await?;
    let key = input.target.ok_or_else(|| laravel::abort(422))?;
    db::transaction(async |tx| {
        if !recovery::local(tx, id).await?
            || db::query!(
                tx,
                "DELETE FROM platform_passkeys WHERE id={key} AND user_id={id}"
            )
            .delete()
            .await?
                != 1
        {
            return Err(laravel::abort(403));
        }
        invalidate(tx, id).await?;
        changed(tx, id, "Removed passkey").await
    })
    .await?;
    auth.logout_current_device().await?;
    Ok(Redirect::to("/administration/login"))
}

pub async fn begin(session: Session, Valid(form): Valid<Recovery>) -> laravel::Result<Json<Value>> {
    let email = form.email.trim().to_lowercase();
    db::transaction(async |tx| {
        let id: i64 = db::query!(
            tx,
            "SELECT u.id FROM users u JOIN platform_passkeys k ON k.user_id=u.id WHERE
            lower(u.email)={email} LIMIT 1"
        )
        .scalar()
        .await?
        .ok_or_else(|| laravel::abort(403))?;
        eligible(tx, id).await?;
        let (options, state) = webauthn()?
            .start_passkey_authentication(&keys(tx, id).await?)
            .map_err(invalid)?;
        challenge::store(tx, &session, Some(id), "passkey", &state).await?;
        Ok(Json(json!(options)))
    })
    .await
}
#[derive(Deserialize, Validate)]
#[validate(anyone)]
pub struct Assertion {
    credential: Value,
}
pub async fn login(
    auth: Auth<User>,
    session: Session,
    Json(form): Json<Assertion>,
) -> laravel::Result<&'static str> {
    let (owner, state) = challenge::take::<PasskeyAuthentication>(&session, "passkey").await?;
    let id = owner.ok_or_else(|| laravel::abort(403))?;
    let result = webauthn()?
        .finish_passkey_authentication(
            &serde_json::from_value(form.credential).map_err(invalid)?,
            &state,
        )
        .map_err(invalid)?;
    if !result.user_verified() {
        return Err(laravel::abort(403));
    }
    let fingerprint = hex::encode(Sha256::digest(result.cred_id().as_slice()));
    db::transaction(async |tx| {
        eligible(tx, id).await?;
        let mut key = keys(tx, id)
            .await?
            .into_iter()
            .find(|k| k.cred_id() == result.cred_id())
            .ok_or_else(|| laravel::abort(403))?;
        if key.update_credential(&result) != Some(true) && result.counter() > 0 {
            return Err(laravel::abort(403));
        }
        let value = json!(key).to_string();
        db::query!(
            tx,
            "UPDATE platform_passkeys SET credential=CAST({value} AS jsonb),last_used=now() WHERE
            user_id={id} AND id={fingerprint}"
        )
        .update()
        .await?;
        Ok(())
    })
    .await?;
    let user = User::query().find_or_fail(id).await?;
    session.invalidate()?;
    auth.login(&user).await?;
    Ok("ok")
}
