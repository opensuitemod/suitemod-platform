mod access;
#[cfg(feature = "admin")]
mod administration;
#[cfg(feature = "admin")]
mod applications;
mod identity;
#[cfg(feature = "lending")]
mod lending;
#[cfg(feature = "admin")]
mod notifications;
#[cfg(feature = "admin")]
mod operations;
#[cfg(feature = "admin")]
mod panel;
mod repository;
#[cfg(feature = "admin")]
mod security;
#[cfg(feature = "fixtures")]
mod seed;
mod staff;

use identity::User;
use laravel::prelude::*;
use laravel::{Application, model};

laravel::db::migrations!(fn migrations = "database/migrations");

#[cfg(feature = "lending")]
laravel::db::migrations!(fn lending_migrations = "database/lending");

pub fn configure() -> laravel::foundation::ApplicationBuilder {
    #[cfg(feature = "admin")]
    administration::catalog::initialize();
    let builder = Application::configure().with_migrations(migrations());
    #[cfg(feature = "lending")]
    let builder = builder.with_migrations(lending_migrations());
    builder
        .with_providers(|providers| {
            providers.add(access::PlatformProvider);
            #[cfg(feature = "admin")]
            if security::oidc::enabled() {
                providers.add(laravel_openid_connect::OpenIdConnect);
            }
        })
        .with_config(|_config, _| {
            #[cfg(feature = "admin")]
            security::oidc::configure(_config);
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_middleware(|_middleware, _| {
            #[cfg(feature = "admin")]
            _middleware.web(|web| {
                web.append(operations::capture);
                web.append(security::oidc::guard);
                web.append(laravel::inertia::middleware(panel::Inertia));
            });
        })
        .with_routing(|routing, _| {
            routing.web(routes).health("/up");
            #[cfg(feature = "admin")]
            routing.api(|route| {
                route.post("/accounts/webhook", security::delivery::webhook);
            });
        })
}

fn routes(route: &mut Router) {
    #[cfg(feature = "admin")]
    panel::routes(route);
    if cfg!(feature = "admin") {
        return;
    }
    route.get("/", identity::login_page);
    route.post("/login", identity::login);
    route.post("/logout", identity::logout);
    route.get("/staff", staff::home);
    route.get("/staff/{org}", staff::show);
    route.get("/staff/{org}/directory.csv", staff::export);
    route.post("/staff/{org}/exports", staff::change);
}
