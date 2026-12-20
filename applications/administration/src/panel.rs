use crate::{administration, identity::User};
use laravel::{
    auth::Authenticated,
    http::{IntoResponse, Json, Redirect, Request, Response},
    inertia::{self, props},
    routing::Router,
};

pub struct Inertia;
impl inertia::Middleware for Inertia {}

pub fn routes(route: &mut Router) {
    route.redirect("/", "/administration");
    route.redirect("/admin", "/administration");
    route.get("/administration", home);
    route.get("/administration/login", crate::identity::login_page);
    route.post("/administration/login", crate::identity::login);
    route.post("/administration/logout", crate::identity::logout);
    use crate::security;
    route.get("/administration/notifications", crate::notifications::inbox);
    route.post(
        "/administration/notifications",
        crate::notifications::change,
    );
    route.post(
        "/administration/delivery/resend",
        security::delivery::resend,
    );
    route.get("/administration/register", security::form);
    route.post("/administration/register", security::passkeys::register);
    route.post("/administration/register/save", security::passkeys::save);
    route.post("/administration/passkey", security::passkeys::begin);
    route.post("/administration/passkey/login", security::passkeys::login);
    route.get("/administration/remove", security::form);
    route.post("/administration/remove", security::passkeys::remove);
    route.post("/administration/oidc", security::oidc::start);
    route.get("/administration/oidc/callback", security::oidc::callback);
    route.get("/administration/step-up", security::signin::prompt);
    route.post("/administration/step-up", security::signin::verify);
    for path in ["lost", "codes", "replace", "assist"] {
        route.get(&format!("/administration/{path}"), security::form);
    }
    route.post("/administration/lost", security::recovery::lost);
    route.post("/administration/finish", security::recovery::finish);
    route.post("/administration/codes", security::recovery::codes);
    route.post("/administration/replace", security::recovery::replace);
    route.post("/administration/assist", security::recovery::assist);
    for path in [
        "/administration/recover",
        "/administration/claim",
        "/administration/enroll",
    ] {
        route.get(path, security::form);
    }
    route.post("/administration/recover", security::recover);
    route.post("/administration/claim", security::claim);
    route.post("/administration/enroll", security::enroll);
    route.post("/administration/verify", security::verify);
    route.post("/administration/external", security::external);
    for path in [
        "/administration/organizations",
        "/administration/organizations/{record}/view",
        "/administration/profile",
        "/administration/activity",
        "/administration/security",
        "/administration/help",
        "/administration/whats-new",
        "/administration/home",
        "/administration/users",
        "/administration/users/create",
        "/administration/users/{record}/view",
        "/administration/users/{record}/edit",
        "/administration/users/{record}/access",
        "/administration/roles",
        "/administration/roles/create",
        "/administration/roles/{record}/view",
        "/administration/roles/{record}/edit",
        "/administration/roles/{record}/permissions",
        "/administration/applications",
        "/administration/appearance",
        "/administration/authentication",
        "/administration/delivery",
        "/administration/troubleshooting",
    ] {
        route.get(path, show);
    }
    route.get("/administration/guidance", guidance);
    route.post("/administration/change", save);
    #[cfg(feature = "lending")]
    {
        route.get("/lending/{record}", show);
        route.post("/lending/change", crate::lending::save);
    }
    route.post("/administration/directory", directory);
    if cfg!(feature = "fixtures") {
        route.get("/staff/{record}", show);
        route.get("/staff/{org}/directory.csv", crate::staff::export);
    }
}

#[laravel::auth::page(home)]
async fn home() -> Redirect {
    Redirect::to("/administration/home")
}

async fn show(
    user: Authenticated<User>,
    access: laravel::container::Inject<suitemod_platform_access::Access>,
    session: laravel::session::Session,
    req: Request,
) -> laravel::Result<inertia::Page> {
    let path = req.uri().path();
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    let (section, key) = match parts.as_slice() {
        #[cfg(feature = "lending")]
        ["lending", id] => ("lending", Some(*id)),
        ["staff", id] => ("staff", Some(*id)),
        [_, section, id, _] => (*section, Some(*id)),
        [_, section, ..] => (*section, None),
        _ => return Err(laravel::abort(404)),
    };
    let record = key
        .map(str::parse::<i64>)
        .transpose()
        .map_err(|_| laravel::abort(404))?;
    let model = administration::overview(
        &user,
        access,
        section,
        record,
        parts.last().copied().unwrap_or(""),
        &session.id(),
    )
    .await?;
    if record.is_some() && matches!(section, "users" | "roles") {
        let key = if section == "users" {
            "people"
        } else {
            "roles"
        };
        if model[key].as_array().is_none_or(|rows| rows.is_empty()) {
            return Err(laravel::abort(404));
        }
    }
    let csrf = laravel::session::csrf_token()?;
    Ok(inertia::render("Administration", props! {model,csrf})
        .encrypt_history(true)
        .with_header("cache-control", "private, no-store"))
}

#[derive(serde::Deserialize, laravel::validation::Validate)]
#[validate(authenticated)]
struct Submission {
    change: serde_json::Value,
}

async fn save(
    user: Authenticated<User>,
    session: laravel::session::Session,
    Json(form): Json<Submission>,
) -> laravel::Result<&'static str> {
    let change = serde_json::from_value(form.change).map_err(|_| laravel::abort(422))?;
    administration::save(user.id, change, &session.id()).await?;
    Ok("saved")
}

// Scope the guide feed to the workflows available to this administrator.
async fn guidance(
    user: Authenticated<User>,
    access: laravel::container::Inject<suitemod_platform_access::Access>,
) -> laravel::Result<Response> {
    let (staff_visible, lending_visible, auth) = laravel::db::transaction(async |tx| {
        #[cfg(feature = "lending")]
        let (auth, branches) = administration::authority::workspace(tx, user.id).await?;
        #[cfg(not(feature = "lending"))]
        let auth = administration::account(tx, user.id).await?;
        #[cfg(feature = "lending")]
        let lending_visible = !crate::lending::choices(&branches).is_empty();
        #[cfg(not(feature = "lending"))]
        let lending_visible = false;
        let contexts = crate::repository::contexts(tx, access, user.id, None).await?;
        Ok((
            cfg!(feature = "fixtures")
                && auth.permits("staff")
                && !crate::staff::choices(&user, &contexts).await?.is_empty(),
            lending_visible,
            auth,
        ))
    })
    .await?;
    let mut guides: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../resources/documentation/guides.json"))
            .map_err(|_| laravel::abort(500))?;
    guides.retain(|guide| lending_visible || guide["id"] != "equipment");
    guides.retain(|guide| staff_visible || guide["id"] != "staff");
    guides.retain(|g| {
        auth.root
            || g["contexts"].as_array().is_some_and(|list| {
                list.iter().all(|c| {
                    let context = c.as_str().unwrap_or("");
                    auth.permits(context.split('/').next().unwrap_or(""))
                        && !matches!(
                            context,
                            "users/edit" | "users/create" | "roles/edit" | "roles/create" | "home"
                        )
                })
            })
    });
    let mut releases = administration::releases(staff_visible)?;
    releases.retain(|r| {
        auth.root || r["module"] == "Staff" || (auth.users() && r["module"] == "Access")
    });
    let modules: Vec<_> = [
        "Users",
        "Access",
        "Staff",
        "Equipment lending",
        "Applications",
        "Appearance",
        "Account",
    ]
    .into_iter()
    .filter(|name| {
        guides
            .iter()
            .chain(&releases)
            .any(|item| item["module"] == *name)
    })
    .collect();
    Ok(serde_json::json!({"guides":guides,"moduleOrder":modules,"releases":releases, "updates":include_str!("../resources/documentation/updates.md")})
        .to_string()
        .with_header("content-type","application/json")
        .with_header("cache-control","private, no-store"))
}

#[derive(serde::Deserialize, laravel::validation::Validate)]
#[validate(authenticated)]
struct Listing {
    filter: serde_json::Value,
}
async fn directory(
    user: Authenticated<User>,
    Json(form): Json<Listing>,
) -> laravel::Result<Response> {
    let filter = serde_json::from_value(form.filter).map_err(|_| laravel::abort(422))?;
    Ok(administration::directory::page(user.id, filter)
        .await?
        .with_header("content-type", "application/json")
        .with_header("cache-control", "private, no-store"))
}
