//! Never adopt a custom role or silently replace its grants during synchronization.
use super::catalog;
use laravel::db::{self, Transaction};
use serde_json::{Value, json};
use std::collections::BTreeSet;

type Definition = (&'static str, &'static str, &'static [&'static str]);
fn definitions() -> impl Iterator<Item = Definition> {
    catalog().iter().flat_map(|app| {
        app.roles
            .iter()
            .map(|role| (app.id, role.name, role.permissions))
    })
}
#[derive(db::FromRow)]
struct Role {
    id: i64,
    standard: bool,
    application: String,
}
#[derive(db::FromRow)]
struct Key {
    permission: String,
}

pub async fn preview(tx: &mut Transaction<'_>) -> laravel::Result<Value> {
    let mut changes = Vec::new();
    for (app, name, keys) in definitions() {
        let role: Option<Role> = db::query!(
            tx,
            "SELECT id,standard,application FROM platform_roles WHERE lower(name)=lower({name})"
        )
        .select_as()
        .await?
        .into_iter()
        .next();
        let mut existing = BTreeSet::new();
        if let Some(r) = &role {
            if !r.standard || r.application != app {
                changes.push(json!({"role":name,"conflict":true}));
                continue;
            }
            let id = r.id;
            let rows: Vec<Key> = db::query!(
                tx,
                "SELECT permission FROM platform_grants WHERE role_id={id}"
            )
            .select_as()
            .await?;
            existing.extend(rows.into_iter().map(|k| k.permission));
        }
        let expected = keys.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
        if existing != expected || role.is_none() {
            changes.push(json!({"role":name,"application":app,"add":expected.difference(&existing).collect::<Vec<_>>(),"remove":existing.difference(&expected).collect::<Vec<_>>()}));
        }
    }
    Ok(json!(changes))
}
pub async fn apply(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let changes = preview(tx).await?;
    if changes
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["conflict"] == true)
    {
        return Err(laravel::abort(409));
    }
    for (app, name, keys) in definitions() {
        let id:i64=db::query!(tx,"INSERT INTO platform_roles(name,application,standard) VALUES({name},{app},true) ON CONFLICT(name) DO UPDATE SET name=EXCLUDED.name WHERE platform_roles.standard AND platform_roles.application={app} RETURNING id").scalar().await?.ok_or_else(||laravel::abort(409))?;
        db::query!(tx, "DELETE FROM platform_grants WHERE role_id={id}")
            .delete()
            .await?;
        for &permission in keys {
            db::query!(tx, "INSERT INTO platform_grants VALUES({id},{permission})")
                .insert()
                .await?;
        }
    }
    Ok(())
}
