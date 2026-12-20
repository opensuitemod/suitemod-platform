use crate::access::{OrganizationContext, StaffPolicy};
use crate::identity::User;
use crate::repository;
use directory_export::csv;
use laravel::auth::{Authenticated, Authorizable};
use laravel::container::Inject;
use laravel::db;
use laravel::http::{IntoResponse, Redirect, Response};
use laravel::routing::Params;
use laravel::validation::{Valid, Validate};
use laravel::view::{data, view};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use suitemod_platform_access::Access;

#[derive(Serialize)]
pub(crate) struct Organization {
    pub(crate) id: i64,
    name: String,
}

pub(crate) async fn choices(
    user: &User,
    contexts: &BTreeMap<i64, OrganizationContext>,
) -> laravel::Result<Vec<Organization>> {
    let mut organizations = Vec::new();
    for ctx in contexts.values() {
        if user.can(StaffPolicy::view, ctx).await? {
            organizations.push(Organization {
                id: ctx.org,
                name: ctx.name.clone(),
            });
        }
    }
    Ok(organizations)
}

#[cfg_attr(not(feature = "admin"), laravel::auth::page(home))]
pub async fn home(user: Authenticated<User>, access: Inject<Access>) -> laravel::Result<Redirect> {
    db::transaction(async |tx| {
        let contexts = repository::contexts(tx, access, user.id, None).await?;
        let org = choices(&user, &contexts)
            .await?
            .first()
            .ok_or_else(|| laravel::abort(403))?
            .id;
        Ok(Redirect::to(format!("/staff/{org}")))
    })
    .await
}

pub async fn show(
    user: Authenticated<User>,
    Params(org): Params<i64>,
    access: Inject<Access>,
) -> laravel::Result<laravel::view::View> {
    db::transaction(async |tx| {
        let contexts = repository::contexts(tx, access, user.id, None).await?;
        let ctx = contexts.get(&org).ok_or_else(|| laravel::abort(404))?;
        user.authorize(StaffPolicy::view, ctx).await?;
        let can_export = user.can(StaffPolicy::export, ctx).await?;
        let can_manage = user.can(StaffPolicy::manage, ctx).await?;
        let choices = choices(&user, &contexts).await?;
        let staff = repository::staff(tx, org).await?;
        Ok(view("staff", data! {
            name => &user.name, org => org, company => &ctx.name, choices => choices, staff => staff,
            can_export => can_export, can_manage => can_manage, revision => ctx.revision,
            enabled => ctx.settings.modules["staff"]["export"]
        }).with_header("cache-control", "private, no-store"))
    }).await
}

pub async fn export(
    user: Authenticated<User>,
    Params(org): Params<i64>,
    access: Inject<Access>,
) -> laravel::Result<Response> {
    db::transaction(async |tx| {
        let ctx = repository::context(tx, access, user.id, org).await?;
        #[cfg(feature = "admin")]
        crate::administration::authorize(tx, user.id).await?;
        user.authorize(StaffPolicy::view, &ctx).await?;
        user.authorize(StaffPolicy::export, &ctx).await?;
        let staff = repository::staff(tx, org).await?;
        Ok(csv(staff
            .iter()
            .map(|row| (row.name.as_str(), row.team.as_str())))
        .with_header("content-type", "text/csv; charset=utf-8")
        .with_header("content-disposition", "attachment; filename=\"staff.csv\"")
        .with_header("cache-control", "private, no-store"))
    })
    .await
}

#[derive(Deserialize, Validate)]
#[validate(authenticated)]
pub struct Change {
    #[validate(required)]
    revision: i64,
    #[validate(required)]
    enabled: bool,
}

pub async fn change(
    user: Authenticated<User>,
    Params(org): Params<i64>,
    access: Inject<Access>,
    Valid(change): Valid<Change>,
) -> laravel::Result<Redirect> {
    db::transaction(async |tx| {
        let mut ctx = repository::for_update(tx, access, user.id, org).await?;
        user.authorize(StaffPolicy::manage, &ctx).await?;
        if ctx.revision != change.revision {
            return Err(laravel::abort(409));
        }
        if change.enabled != ctx.settings.modules["staff"]["export"] {
            ctx.access
                .platform()
                .update_modules(
                    &mut ctx.settings,
                    "staff",
                    [("export".into(), change.enabled)].into(),
                )
                .map_err(|_| laravel::abort(422))?;
            repository::save_export(tx, &ctx, change.enabled).await?;
        }
        Ok(Redirect::to(format!("/staff/{org}")))
    })
    .await
}
