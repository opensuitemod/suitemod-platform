//! HTTP and PostgreSQL adapters for the optional equipment application.
mod commands;
#[cfg(feature = "fixtures")]
pub mod fixtures;
pub use commands::save;

use crate::administration::registered::Branch;
use equipment_lending::Action;
use laravel::db::{self, Transaction};
use serde_json::{Value, json};

pub fn choices(branches: &[Branch]) -> Vec<&Branch> {
    branches.iter().filter(|b| b.can(Action::View)).collect()
}

fn parse(value: Option<String>) -> laravel::Result<Value> {
    serde_json::from_str(&value.ok_or_else(|| laravel::abort(500))?)
        .map_err(|_| laravel::abort(500))
}

pub async fn project(
    tx: &mut Transaction<'_>,
    org: i64,
    branches: &[&Branch],
) -> laravel::Result<Value> {
    let branch = branches
        .iter()
        .find(|b| b.id == org)
        .ok_or_else(|| laravel::abort(403))?;
    let organizations: Vec<_> = branches
        .iter()
        .map(|b| json!({"id":b.id,"name":b.name}))
        .collect();
    let issue = branch.can(Action::Issue);
    let borrowers = if issue {
        parse(
            db::query!(
                tx,
                "SELECT COALESCE(json_agg(json_build_object('id',u.id,'name',u.name)
          ORDER BY u.name,u.id),'[]')::text FROM memberships m JOIN users u ON m.user_id=u.id
          WHERE m.org_id={org} AND m.active AND m.eligible AND u.active"
            )
            .scalar()
            .await?,
        )?
    } else {
        json!([])
    };
    let rows=parse(db::query!(tx,"SELECT COALESCE(json_agg(json_build_object(
        'id',a.id,'name',a.name,'tag',a.tag,'revision',a.revision,'borrower',u.name,'due',l.due_on,
        'renewed',l.renewed_by IS NOT NULL,'overdue',COALESCE(l.due_on < (now() AT TIME ZONE 'UTC')::date,false))
        ORDER BY l.due_on NULLS LAST,a.name,a.id),'[]')::text FROM lending_assets a
        LEFT JOIN lending_loans l ON a.id=l.asset_id AND l.returned_at IS NULL
        LEFT JOIN users u ON u.id=l.borrower WHERE a.org_id={org}").scalar().await?)?;
    Ok(
        json!({"org":org,"organizations":organizations,"rows":rows,"borrowers":borrowers,
        "allowed":{"issue":issue,"add":branch.can(Action::Add),"renew":branch.can(Action::Renew),"return":branch.can(Action::Return)}}),
    )
}

// Personal access needs entry, never the permission to see other borrowers.
pub async fn personal(
    tx: &mut Transaction<'_>,
    actor: i64,
    branches: &[Branch],
) -> laravel::Result<Value> {
    if branches.is_empty() {
        return Ok(Value::Null);
    }
    let ids = json!(branches.iter().map(|b| b.id).collect::<Vec<_>>()).to_string();
    parse(db::query!(tx,"SELECT COALESCE(json_agg(json_build_object('tag',a.tag,'name',a.name,'organization',o.name,'due',l.due_on)
        ORDER BY l.due_on,a.id),'[]')::text FROM lending_loans l JOIN lending_assets a ON a.id=l.asset_id
        JOIN organizations o ON o.id=a.org_id WHERE l.borrower={actor} AND l.returned_at IS NULL
        AND a.org_id IN (SELECT value::bigint FROM jsonb_array_elements_text(CAST({ids} AS jsonb)))").scalar().await?)
}
