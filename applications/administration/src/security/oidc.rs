//! Only an operator-provisioned (issuer, subject) can start a local session.
use super::delivery::setting;
use super::*;
use laravel::console::Console;
use laravel_openid_connect::{self as oidc, OpenIdConnectConfig, ProviderConfig, TokenAuthMethod};
use serde::Serialize;

const PROVIDER: &str = "suitemod";
// The pinned driver's session keys. Move pending state into our encrypted,
// single-use challenge and discard the driver's optional logout token.
const PENDING: &str = "openid-connect.pending.suitemod";
const LOGIN: &str = "openid-connect.login";
const CALLBACK: &str = "/administration/oidc/callback";
fn unavailable<T>(_: T) -> laravel::Error {
    laravel::abort(503)
}
fn refused<T>(_: T) -> laravel::Error {
    laravel::abort(403)
}

fn secure(url: &reqwest::Url) -> bool {
    (url.scheme() == "https"
        || cfg!(feature = "fixtures")
            && url.scheme() == "http"
            && url.host_str() == Some("127.0.0.1"))
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}

fn scope() -> Option<Vec<i64>> {
    let value = setting("SUITEMOD_OIDC_SCOPE")?;
    if value == "installation" {
        return Some(vec![]);
    }
    value
        .split(',')
        .map(|v| v.trim().parse().ok().filter(|n| *n > 0))
        .collect()
}

pub fn issues() -> Vec<&'static str> {
    let mut problems = vec![];
    if ![
        "ISSUER",
        "CLIENT_ID",
        "CLIENT_SECRET",
        "SCOPE",
        "ACR",
        "TENANT",
        "DOMAIN",
    ]
    .iter()
    .any(|s| setting(&format!("SUITEMOD_OIDC_{s}")).is_some())
    {
        return problems;
    }
    for item in ["SUITEMOD_OIDC_CLIENT_ID", "SUITEMOD_OIDC_CLIENT_SECRET"] {
        if setting(item).is_none() {
            problems.push(item)
        }
    }
    if scope().is_none() {
        problems.push("Set SUITEMOD_OIDC_SCOPE to organization IDs or installation")
    }
    match setting("SUITEMOD_OIDC_ISSUER").and_then(|v| reqwest::Url::parse(&v).ok()) {
        Some(url) if secure(&url) && url.query().is_none() => {
            if url.host_str() == Some("login.microsoftonline.com")
                && !setting("SUITEMOD_OIDC_TENANT").is_some_and(|t| {
                    uuid::Uuid::parse_str(&t).is_ok() && url.path() == format!("/{t}/v2.0")
                })
            {
                problems.push(
                    "Use a tenant-specific Microsoft issuer and matching SUITEMOD_OIDC_TENANT UUID",
                )
            }
            if url.host_str() == Some("accounts.google.com")
                && setting("SUITEMOD_OIDC_DOMAIN").is_none()
            {
                problems.push("Set SUITEMOD_OIDC_DOMAIN for Workspace")
            }
        }
        _ => problems.push("Set an HTTPS SUITEMOD_OIDC_ISSUER"),
    }
    problems
}
pub fn enabled() -> bool {
    setting("SUITEMOD_OIDC_ISSUER").is_some() && issues().is_empty()
}

fn required(key: &str) -> laravel::Result<String> {
    setting(key).ok_or_else(|| laravel::abort(503))
}
fn issuer() -> laravel::Result<String> {
    if !enabled() {
        return Err(laravel::abort(503));
    }
    required("SUITEMOD_OIDC_ISSUER")
}

pub fn configure(config: &mut laravel::config::Config) {
    // Only Suitemod's explicitly configured issuer may authenticate. Ignore
    // generic social login settings, including verification overrides.
    let mut settings = OpenIdConnectConfig::default();
    if let (Ok(issuer), Ok(origin)) = (issuer(), origin()) {
        settings.providers.insert(
            PROVIDER.into(),
            ProviderConfig {
                issuer: Some(issuer.clone()),
                client_id: setting("SUITEMOD_OIDC_CLIENT_ID"),
                client_secret: setting("SUITEMOD_OIDC_CLIENT_SECRET"),
                redirect: Some(format!("{origin}{CALLBACK}")),
                scopes: vec!["openid".into()],
                token_auth_method: Some(TokenAuthMethod::ClientSecretBasic),
                verify_jwt: Some(true),
                use_nonce: Some(true),
                user_info: Some(false),
                require_email: Some(false),
                http_timeout: Some(8.0),
                cache_ttl: Some(30),
                ..ProviderConfig::new(issuer)
            },
        );
    }
    config.set(settings);
}

async fn discover(expected: &str) -> laravel::Result<()> {
    let provider = oidc::issuer(PROVIDER).await.map_err(unavailable)?;
    let meta = provider.discover().await.map_err(unavailable)?;
    let valid = |url: &str| reqwest::Url::parse(url).is_ok_and(|url| secure(&url));
    if meta.issuer != expected
        || !valid(&meta.authorization_endpoint)
        || !valid(&meta.token_endpoint)
        || !meta.jwks_uri.as_deref().is_some_and(valid)
        || meta.id_token_signing_alg_values_supported.is_empty()
    {
        return Err(laravel::abort(503));
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Flow {
    issuer: String,
    policy: String,
    pending: Value,
}

pub async fn start(session: Session, req: Request) -> laravel::Result<Redirect> {
    let issuer = issuer()?;
    discover(&issuer).await?;
    let redirect = oidc::redirect(&req, PROVIDER).await.map_err(unavailable)?;
    let flow = Flow {
        issuer,
        policy: policy_id(),
        pending: session.pull(PENDING).ok_or_else(|| laravel::abort(503))?,
    };
    db::transaction(async |tx| challenge::store(tx, &session, None, "oidc", &flow).await).await?;
    Ok(redirect.with_header("referrer-policy", "no-referrer"))
}

#[derive(Serialize, Deserialize)]
pub(super) struct Binding {
    pub(super) user: i64,
    issuer: String,
    subject: String,
    policy: String,
}
impl Binding {
    pub(super) async fn verify(&self, tx: &mut Transaction<'_>) -> laravel::Result<()> {
        let Self {
            user,
            issuer: iss,
            subject,
            policy,
        } = self;
        if issuer()? != *iss || *policy != policy_id() {
            return Err(laravel::abort(403));
        }
        let auth = authorize(tx, *user).await?;
        let provider_mfa = setting("SUITEMOD_OIDC_ACR").is_some();
        let bound: bool = db::query!(tx, "SELECT EXISTS(SELECT FROM platform_identities m LEFT JOIN platform_identity i ON i.user_id=m.user_id
            WHERE m.issuer={iss} AND m.subject={subject} AND m.user_id={user} AND (NOT m.sso_only OR {provider_mfa}) AND NOT COALESCE(i.recovering,false))").scalar().await?.unwrap_or(false);
        let orgs = scope().ok_or_else(|| laravel::abort(403))?;
        if !bound || auth.root && setting("SUITEMOD_OIDC_CENTRAL").as_deref() != Some("allow") {
            return Err(laravel::abort(403));
        }
        // For an institution-specific issuer the entire local account must fit its trust boundary.
        if !orgs.is_empty() {
            let allowed = json!(orgs).to_string();
            if auth.root
                || !auth.powers.is_empty()
                || auth.organizations.is_empty()
                || !auth.organizations.iter().all(|o| orgs.contains(o))
                || db::query!(tx, "SELECT EXISTS(SELECT FROM memberships WHERE user_id={user} AND active AND org_id NOT
            IN (SELECT jsonb_array_elements_text(CAST({allowed} AS jsonb))::bigint))")
                    .scalar::<bool>()
                    .await?
                    .unwrap_or(true)
            {
                return Err(laravel::abort(403));
            }
        }
        Ok(())
    }
}
fn policy_id() -> String {
    digest(
        &json!(
            ["CLIENT_ID", "TENANT", "DOMAIN", "ACR", "CENTRAL", "SCOPE"]
                .map(|k| setting(&format!("SUITEMOD_OIDC_{k}")))
        )
        .to_string(),
    )
}
pub(super) async fn finish(
    auth: Auth<User>,
    session: Session,
    binding: Binding,
) -> laravel::Result<Redirect> {
    db::transaction(async |tx| binding.verify(tx).await).await?;
    let person = User::query().find_or_fail(binding.user).await?;
    session.invalidate()?;
    auth.login(&person).await?;
    session.put("organization_login", binding);
    Ok(Redirect::to("/administration/home").with_header("referrer-policy", "no-referrer"))
}

pub async fn callback(
    auth: Auth<User>,
    session: Session,
    req: Request,
) -> laravel::Result<Redirect> {
    let (_, flow) = challenge::take::<Flow>(&session, "oidc").await?;
    let url = reqwest::Url::parse(&format!("{}{}", origin()?, req.uri())).map_err(refused)?;
    if flow.issuer != issuer()? || flow.policy != policy_id() {
        return Err(laravel::abort(403));
    }
    for field in ["state", "code"] {
        let mut pairs = url.query_pairs().filter(|(key, _)| key == field);
        let (_, value) = pairs.next().ok_or_else(|| laravel::abort(403))?;
        if value.is_empty() || pairs.next().is_some() {
            return Err(laravel::abort(403));
        }
    }
    discover(&flow.issuer).await?;
    session.put(PENDING, flow.pending);
    let result = oidc::user(&req, PROVIDER).await;
    session.forget(PENDING);
    session.forget(LOGIN);
    // Only the verified ID token contributes claims. UserInfo is disabled.
    let claims = result.map_err(refused)?.raw;
    let subject = claims["sub"]
        .as_str()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| laravel::abort(403))?;
    let audience = required("SUITEMOD_OIDC_CLIENT_ID")?;
    if claims["iss"] != flow.issuer
        || !(claims["aud"] == audience || claims["aud"] == json!([audience]))
        || !claims["iat"].is_number()
        || claims.get("azp").is_some_and(|v| v != &audience)
        || setting("SUITEMOD_OIDC_TENANT").is_some_and(|t| claims["tid"] != t)
        || setting("SUITEMOD_OIDC_DOMAIN").is_some_and(|d| claims["hd"] != d)
    {
        return Err(laravel::abort(403));
    }
    let iss = flow.issuer;
    let binding = db::transaction(async |tx| {
        let user: i64 = db::query!(
            tx,
            "SELECT user_id FROM platform_identities WHERE issuer={iss} AND subject={subject}"
        )
        .scalar()
        .await?
        .ok_or_else(|| laravel::abort(403))?;
        let binding = Binding {
            issuer: iss,
            subject: subject.to_string(),
            user,
            policy: policy_id(),
        };
        binding.verify(tx).await?;
        Ok(binding)
    })
    .await?;
    if let Some(acr) = setting("SUITEMOD_OIDC_ACR") {
        if claims["acr"] != acr {
            return Err(laravel::abort(403));
        }
        return finish(auth, session, binding).await;
    }
    super::signin::organization(session, binding).await
}

/// Provision one reviewed user ID and subject. No lookup by email.
#[laravel::console::command("accounts:link")]
async fn link(console: &mut Console) -> laravel::Result<()> {
    let id = required("SUITEMOD_USER_ID")?
        .parse::<i64>()
        .map_err(refused)?;
    let sub = required("SUITEMOD_SUBJECT")?;
    let iss = issuer()?;
    let only = match setting("SUITEMOD_LOGIN_MODE").as_deref() {
        None | Some("mixed") => false,
        Some("sso") => true,
        _ => return Err(laravel::abort(422)),
    };
    db::transaction(async |tx| {
        let actor = authorize(tx, id).await?;
        if only && actor.root
            || actor.root && setting("SUITEMOD_OIDC_CENTRAL").as_deref() != Some("allow")
        {
            return Err(laravel::abort(403));
        }
        if only && setting("SUITEMOD_OIDC_ACR").is_none() {
            return Err(laravel::abort(422));
        }
        db::query!(
            tx,
            "INSERT INTO platform_identities VALUES({id},{iss},{sub},{only})"
        )
        .insert()
        .await?;
        Binding {
            user: id,
            issuer: iss,
            subject: sub,
            policy: policy_id(),
        }
        .verify(tx)
        .await?;
        invalidate(tx, id).await?;
        delivery::notice(tx, id, "linked").await?;
        history::record(
            tx,
            id,
            Some(id),
            "Organization sign-in provisioned by operator",
            json!({"kind":"security","sso_only":only}),
        )
        .await
    })
    .await?;
    console.info("Organization sign-in linked. Existing sessions revoked.");
    Ok(())
}

use laravel::http::{Next, middleware};
#[middleware]
pub async fn guard(req: Request, next: Next) -> laravel::Result<Response> {
    let path = req.uri().path();
    // No back-channel logout handler is enabled in this application.
    if path.starts_with("/auth/") && path.ends_with("/backchannel-logout") {
        return Err(laravel::abort(404));
    }
    if req.method() == "POST"
        && matches!(
            path,
            "/administration/recover"
                | "/administration/lost"
                | "/administration/login"
                | "/administration/oidc"
                | "/administration/passkey"
                | "/administration/claim"
        )
        && !challenge::limit("source", &req.ip().to_string(), 80).await?
    {
        return Err(laravel::abort(429));
    }
    if path != "/administration/logout"
        && let Some(binding) = req.session()?.get::<Binding>("organization_login")
    {
        db::transaction(async |tx| binding.verify(tx).await).await?;
    }
    let mut response = next.run(req).await;
    response.headers_mut().insert(
        "referrer-policy",
        laravel::http::HeaderValue::from_static("no-referrer"),
    );
    response.headers_mut().insert(
        "cache-control",
        laravel::http::HeaderValue::from_static("private, no-store"),
    );
    Ok(response)
}
