//! All access to staff rows uses the selected organization's ID.
use crate::access::OrganizationContext;
use laravel::{
    container::Inject,
    db::{self, Transaction},
};
use serde::Serialize;
use std::collections::BTreeMap;
use suitemod_platform_access::{Access, Grants};
use suitemod_platform_core::Configuration;

#[derive(db::FromRow)]
struct GrantRow {
    user_id: i64,
    org_id: i64,
    name: String,
    revision: i64,
    active: bool,
    account_active: bool,
    eligible: bool,
    directory: bool,
    reports: bool,
    export: bool,
    role_name: Option<String>,
    permission: Option<String>,
}

pub async fn context(
    tx: &mut Transaction<'_>,
    access: Inject<Access>,
    user: i64,
    org: i64,
) -> laravel::Result<OrganizationContext> {
    contexts(tx, access, user, Some(org))
        .await?
        .remove(&org)
        .ok_or_else(|| laravel::abort(404))
}

/// Load all memberships for navigation or one for a targeted action.
pub async fn contexts(
    tx: &mut Transaction<'_>,
    access: Inject<Access>,
    user: i64,
    org: Option<i64>,
) -> laravel::Result<BTreeMap<i64, OrganizationContext>> {
    // Hold the rows backing a positive decision through the protected operation.
    let rows: Vec<GrantRow> = db::query!(tx, "
        SELECT m.user_id, m.org_id, o.name, o.revision, o.active,
               (u.active AND m.active) AS account_active, m.eligible, o.directory, o.reports, o.export,
               g.role_name, g.permission
        FROM memberships m
        JOIN organizations o ON o.id = m.org_id
        JOIN users u ON u.id = m.user_id
        LEFT JOIN LATERAL (
            SELECT NULL::text AS role_name, permission FROM (
                SELECT permission FROM direct_grants
                WHERE user_id=m.user_id AND org_id=m.org_id FOR SHARE
            ) direct
            UNION ALL
            SELECT role_name, permission FROM (
                SELECT r.role_name, p.permission FROM member_roles r
                JOIN role_grants p USING (org_id, role_name)
                WHERE r.user_id=m.user_id AND r.org_id=m.org_id FOR SHARE OF r, p
            ) inherited
        ) g ON true
        WHERE m.user_id={user} AND m.org_id=COALESCE(CAST({org} AS bigint), m.org_id)
        FOR SHARE OF o, m, u
    ").select_as().await?;
    let mut result = BTreeMap::new();
    for row in rows {
        let ctx = result.entry(row.org_id).or_insert_with(|| {
            let settings = Configuration {
                applications: [("staff".into(), row.active)].into(),
                modules: [(
                    "staff".into(),
                    [
                        ("directory".into(), row.directory),
                        ("reports".into(), row.reports),
                        ("export".into(), row.export),
                    ]
                    .into(),
                )]
                .into(),
            };
            OrganizationContext {
                access: access.clone(),
                user: row.user_id,
                org: row.org_id,
                name: row.name,
                revision: row.revision,
                active: row.account_active,
                eligible: row.eligible,
                settings,
                grants: Grants::default(),
            }
        });
        if let Some(permission) = row.permission {
            let permissions = match row.role_name {
                Some(role) => ctx.grants.roles.entry(role).or_default(),
                None => &mut ctx.grants.direct,
            };
            permissions.insert(permission);
        }
    }
    Ok(result)
}

#[derive(db::FromRow, Serialize)]
pub struct StaffRow {
    pub id: i64,
    pub name: String,
    pub job_title: String,
    pub team: String,
}

pub async fn staff(tx: &mut Transaction<'_>, org: i64) -> laravel::Result<Vec<StaffRow>> {
    db::query!(
        tx,
        "SELECT id,name, job_title, team FROM staff WHERE org_id={org} ORDER BY name, id"
    )
    .select_as()
    .await
}

pub async fn for_update(
    tx: &mut Transaction<'_>,
    access: Inject<Access>,
    user: i64,
    org: i64,
) -> laravel::Result<OrganizationContext> {
    // Resolve authority and revision only after the preceding writer commits.
    db::query!(tx, "SELECT id FROM organizations WHERE id={org} FOR UPDATE")
        .select_one()
        .await?;
    context(tx, access, user, org).await
}

pub async fn save_export(
    tx: &mut Transaction<'_>,
    ctx: &OrganizationContext,
    enabled: bool,
) -> laravel::Result<()> {
    let org = ctx.org;
    let actor = ctx.user;
    let next = ctx.revision + 1;
    db::query!(
        tx,
        "UPDATE organizations SET export={enabled}, revision={next} WHERE id={org}"
    )
    .update()
    .await?;
    db::query!(
        tx,
        "INSERT INTO export_history(org_id, revision, actor_id, enabled)
        VALUES ({org}, {next}, {actor}, {enabled})"
    )
    .insert()
    .await?;
    Ok(())
}
