//! One initial administrator, only on a new installation. No shared password.
use super::{catalog, sync};
use crate::security;
use laravel::{db, hash};

#[db::seeder(default)]
pub async fn bootstrap() -> laravel::Result<()> {
    let email = std::env::var("SUITEMOD_BOOTSTRAP_EMAIL").map_err(|_| laravel::abort(422))?;
    let email = email.trim().to_lowercase();
    if !email.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty() && domain.contains('.') && !domain.contains('@')
    }) || email.chars().any(char::is_whitespace)
    {
        return Err(laravel::abort(422));
    }
    let hash = hash::make(security::random_token()).await?;
    let digest = hash.as_str();
    let settings = serde_json::to_string(&catalog::defaults()).map_err(|_| laravel::abort(500))?;
    db::transaction(async |tx|{
        tx.query("LOCK TABLE platform_settings,users,platform_roles IN EXCLUSIVE MODE").unprepared().await?;
        let empty:Option<bool>=db::query!(tx,"SELECT NOT EXISTS(SELECT FROM users) AND NOT EXISTS(SELECT FROM platform_roles) AND NOT EXISTS(SELECT FROM platform_settings) AND NOT EXISTS(SELECT FROM organizations)").scalar().await?;
        if empty!=Some(true){return Err(laravel::abort(409))}
        db::query!(tx,"INSERT INTO platform_settings(singleton,applications) VALUES(true,CAST({settings} AS jsonb))").insert().await?;
        sync::apply(tx).await?;
        let id:i64=db::query!(tx,"INSERT INTO users(name,email,password,active) VALUES('Administrator',{email},{digest},true) RETURNING id").scalar().await?.ok_or_else(||laravel::abort(500))?;
        db::query!(tx,"INSERT INTO platform_assignments SELECT {id},id FROM platform_roles WHERE standard AND application='administration' AND name='Platform Administrator'").insert().await?;
        security::issue(tx,id,"invite").await
    }).await
}
