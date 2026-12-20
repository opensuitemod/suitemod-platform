//! Password validation creates a short-lived challenge only. A session becomes
//! authenticated after the second factor has been consumed successfully.
use super::*;

const PURPOSE: &str = "sign-in";
const VERIFY: &str = "/administration/step-up";
const LOGIN: &str = "/administration/login";

pub async fn password(
    auth: Auth<User>,
    session: Session,
    email: &str,
    password: &laravel::hash::Password,
) -> laravel::Result<Redirect> {
    if !challenge::limit("password", email, 12).await? {
        return Ok(Redirect::to(LOGIN).with(
            "login_error",
            "Too many attempts. Try again in five minutes.",
        ));
    }
    let Some(person) = auth.validate(email, password).await? else {
        return Ok(Redirect::to(LOGIN).with(
            "login_error",
            "Check your email and password and try again.",
        ));
    };
    let id = person.id;
    let attempts = digest(&format!("password:{}", email.trim().to_lowercase()));
    session.invalidate()?;
    let destination = db::transaction(async |tx| {
        if !recovery::local(tx, id).await? {
            return Err(laravel::abort(403));
        }
        authorize(tx, id).await?;
        db::query!(tx, "DELETE FROM platform_attempts WHERE key={attempts}")
            .delete()
            .await?;
        let current = person.password.as_str();
        let ready: Option<bool> = db::query!(
            tx,
            "SELECT i.otp IS NOT NULL FROM users u LEFT JOIN platform_identity i ON i.user_id=u.id
            WHERE u.id={id} AND u.password={current} AND NOT COALESCE(i.recovering,false)"
        )
        .scalar()
        .await?;
        match ready {
            Some(true) => {
                challenge::store(
                    tx,
                    &session,
                    Some(id),
                    PURPOSE,
                    &Option::<oidc::Binding>::None,
                )
                .await?;
                Ok(Some(VERIFY))
            }
            Some(false) if cfg!(feature = "fixtures") => Ok(None),
            None => Ok(Some("/administration/lost")),
            _ => Err(laravel::abort(403)),
        }
    })
    .await?;
    if let Some(url) = destination {
        return Ok(Redirect::to(url));
    }
    auth.login(&person).await?;
    Ok(Redirect::to("/administration/home"))
}

pub(super) async fn organization(
    session: Session,
    binding: oidc::Binding,
) -> laravel::Result<Redirect> {
    session.invalidate()?;
    db::transaction(async |tx| {
        challenge::store(tx, &session, Some(binding.user), PURPOSE, &Some(binding)).await
    })
    .await?;
    Ok(Redirect::to(VERIFY))
}

pub async fn prompt(session: Session) -> Response {
    if !session.has(PURPOSE) {
        return Redirect::to(LOGIN).into_response();
    }
    view("factor", data! {failed=>false}).into_response()
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
pub struct Step {
    code: Option<String>,
}

pub async fn verify(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<Step>,
) -> laravel::Result<Response> {
    let key = digest(
        &session
            .get::<String>(PURPOSE)
            .ok_or_else(|| laravel::abort(403))?,
    );
    #[derive(db::FromRow)]
    struct Pending {
        user_id: i64,
        payload: String,
    }
    let result = db::transaction(async |tx| {
        let pending: Vec<Pending> = db::query!(
            tx,
            "SELECT user_id,payload FROM platform_challenges
            WHERE digest={key} AND purpose={PURPOSE} AND expires_at>now() FOR UPDATE"
        )
        .select_as()
        .await?;
        let Some(pending) = pending.first() else {
            return Ok(None);
        };
        let id = pending.user_id;
        let binding: Option<oidc::Binding> = laravel::crypt::decrypt(&pending.payload)?;
        if let Some(ref linked) = binding {
            if linked.user != id {
                return Err(laravel::abort(403));
            }
            linked.verify(tx).await?;
        } else if !recovery::local(tx, id).await? {
            return Err(laravel::abort(403));
        }
        let valid = consume_factor(tx, id, form.code.as_deref().unwrap_or(""), false).await?;
        if valid {
            db::query!(tx, "DELETE FROM platform_challenges WHERE digest={key}")
                .delete()
                .await?;
        }
        Ok(Some((valid, id, binding)))
    })
    .await?;
    let Some((valid, id, binding)) = result else {
        session.forget(PURPOSE);
        return Ok(Redirect::to(LOGIN)
            .with("login_error", "Your sign-in expired. Please start again.")
            .into_response());
    };
    if !valid {
        return Ok(view("factor", data! {failed=>true})
            .with_status(403)
            .into_response());
    }
    if let Some(binding) = binding {
        return Ok(oidc::finish(auth, session, binding).await?.into_response());
    }
    let user = User::query().find_or_fail(id).await?;
    session.invalidate()?;
    auth.login(&user).await?;
    Ok(Redirect::to("/administration/home").into_response())
}
