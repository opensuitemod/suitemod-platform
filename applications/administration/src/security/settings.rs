use super::delivery::setting;
use super::*;

fn problems() -> Vec<&'static str> {
    let mut errors = delivery::problems();
    errors.extend(oidc::issues());
    for name in ["APP_KEY", "DATABASE_URL"] {
        if setting(name).is_none() {
            errors.push(name)
        }
    }
    if setting("DB_CONNECTION").as_deref() != Some("postgres") {
        errors.push("Set DB_CONNECTION=postgres")
    }
    if setting("SUITEMOD_WORKER").is_some_and(|v| v != "continuous") {
        errors.push("Omit SUITEMOD_WORKER for one run or use continuous")
    }
    if origin().is_err() {
        errors.push("APP_URL must be an HTTPS origin without a path")
    }
    if setting("SUITEMOD_GATEWAY_KEY").is_some_and(|k| k.len() < 32) {
        errors.push("SUITEMOD_GATEWAY_KEY must contain at least 32 bytes")
    }
    if setting("SUITEMOD_PASSKEYS").is_some_and(|v| !matches!(v.as_str(), "on" | "off")) {
        errors.push("Set SUITEMOD_PASSKEYS to on or off")
    }
    if setting("SESSION_DRIVER").as_deref() != Some("database") {
        errors.push("Set SESSION_DRIVER=database for revocation")
    }
    if setting("SUITEMOD_OIDC_CENTRAL").is_some_and(|s| s != "allow") {
        errors.push("Omit SUITEMOD_OIDC_CENTRAL or use allow")
    }
    errors
}
pub fn status() -> Value {
    json!({"issues":problems(),"oidc":oidc::enabled(),"callback":origin().ok().map(|url|format!("{url}/administration/oidc/callback")),
           "central":setting("SUITEMOD_OIDC_CENTRAL").as_deref()==Some("allow"),"scope":setting("SUITEMOD_OIDC_SCOPE"),
           "providerMfa":setting("SUITEMOD_OIDC_ACR").is_some(),"passkeys":passkeys::enabled(),"gateway":setting("SUITEMOD_GATEWAY_KEY").is_some()})
}

/// Check account settings without sending mail or contacting an identity provider.
#[laravel::console::command("accounts:check")]
async fn check(console: &mut laravel::console::Console) -> laravel::Result<()> {
    let errors = problems();
    for item in &errors {
        console.error(*item)
    }
    if !errors.is_empty() {
        return Err(laravel::abort(422));
    }
    let driver = delivery::driver();
    console.info(format!("Mail transport: {driver}"));
    if driver == "file" {
        console.info("Private files only. No inbox delivery.")
    } else {
        console.info("Run accounts:deliver every minute or use SUITEMOD_WORKER=continuous.");
        if driver == "resend" && setting("RESEND_WEBHOOK_SECRET").is_none() {
            console.info("Set RESEND_WEBHOOK_SECRET to track bounces and delivery.")
        }
    }
    if oidc::enabled() {
        console.info(format!(
            "OIDC callback: {}/administration/oidc/callback",
            origin()?
        ))
    } else {
        console.info("Organization sign-in disabled.")
    }
    console.info(if passkeys::enabled() {
        "Passkeys enabled."
    } else {
        "Passkeys disabled."
    });
    console.info("Configuration valid. No remote connection attempted.");
    Ok(())
}
