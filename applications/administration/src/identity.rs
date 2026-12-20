use laravel::auth::{Auth, Authenticatable, RememberToken};
use laravel::hash::{Password, PasswordHash};
use laravel::model::model;
use laravel::prelude::*;
#[cfg(not(feature = "admin"))]
use laravel::rate_limit::Limit;
use laravel::time::Timestamp;
use laravel::validation::{Valid, Validate};
use laravel::view::{View, view};
use serde::Deserialize;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Deserialize, Validate)]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
}

#[laravel::auth::page(login)]
pub async fn login_page(session: laravel::session::Session) -> View {
    #[cfg(feature = "admin")]
    let (oidc, passkeys) = (
        crate::security::oidc::enabled(),
        crate::security::passkeys::enabled(),
    );
    #[cfg(not(feature = "admin"))]
    let (oidc, passkeys) = (false, false);
    view(
        if cfg!(feature = "admin") {
            "platform-login"
        } else {
            "login"
        },
        laravel::view::data! {login_error=>session.pull::<String>("login_error"),passkeys=>passkeys,oidc=>oidc,demo=>cfg!(feature="fixtures"),gateway=>std::env::var("SUITEMOD_GATEWAY_KEY").is_ok()},
    )
}

#[cfg(feature = "admin")]
pub async fn login(
    auth: Auth<User>,
    session: laravel::session::Session,
    Valid(form): Valid<Login>,
) -> laravel::Result<Redirect> {
    crate::security::signin::password(auth, session, &form.email, &form.password).await
}

#[cfg(not(feature = "admin"))]
pub async fn login(auth: Auth<User>, Valid(form): Valid<Login>) -> laravel::Result<Redirect> {
    let user = auth
        .attempt(&form.email, &form.password)
        .throttle(Limit::per_minute(8))
        .await?;
    if !user.active {
        auth.logout_current_device().await?;
        return Err(laravel::abort(403));
    }
    Ok(Redirect::to("/staff"))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;
    Ok(Redirect::to("/"))
}
