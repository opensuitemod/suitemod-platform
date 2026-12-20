use super::Command;
use laravel::db::{self, Transaction};
use serde_json::{Value, json};

pub(super) fn target(command: &Command) -> (&'static str, Option<i64>, Option<i64>) {
    match command {
        Command::Profile { id, .. } => ("profile", *id, None),
        Command::Access { id, .. } => ("access", Some(*id), None),
        Command::SetActive { id, .. } => ("status", Some(*id), None),
        Command::Role { id, .. } => ("role", *id, None),
        Command::Permissions { id, .. } | Command::DeleteRole { id } => ("role", Some(*id), None),
        Command::Membership { org, member } => ("membership", Some(member.id), Some(*org)),
        Command::Organization { id, .. } => ("organization", None, *id),
        Command::Delegate { id, .. } => ("delegation", Some(*id), None),
        Command::Applications { .. } => ("applications", None, None),
        Command::Appearance { .. } => ("appearance", None, None),
        Command::OwnProfile { .. } => ("profile", None, None),
        Command::RevokeSessions => ("sessions", None, None),
        Command::Sync => ("catalog", None, None),
    }
}

// Never snapshot contact values, login identifiers, credentials or session IDs.
pub(super) async fn snapshot(
    tx: &mut Transaction<'_>,
    kind: &str,
    id: Option<i64>,
    org: Option<i64>,
) -> laravel::Result<Value> {
    let state:Option<String>=match kind{
        "access"=>db::query!(tx,"SELECT json_build_object(
           'roles',ARRAY(SELECT r.name FROM platform_assignments a JOIN platform_roles r ON r.id=a.role_id WHERE a.user_id={id} ORDER BY r.id),
           'direct',ARRAY(SELECT permission FROM platform_direct WHERE user_id={id} ORDER BY permission))::text").scalar().await?,
        "role"=>db::query!(tx,"SELECT json_build_object('role',name,'application',application,'permissions',ARRAY(SELECT permission FROM platform_grants WHERE role_id={id} ORDER BY permission))::text FROM platform_roles WHERE id={id}").scalar().await?,
        "profile"|"status"=>db::query!(tx,"SELECT json_build_object('active',active)::text FROM users WHERE id={id}").scalar().await?,
        "organization"=>db::query!(tx,"SELECT json_build_object('organization',name,'active',active,'export',export)::text FROM organizations WHERE id={org}").scalar().await?,
        "membership"=>db::query!(tx,"SELECT json_build_object('active',active,
            'staffRoles',ARRAY(SELECT role_name FROM member_roles WHERE user_id={id} AND org_id={org} ORDER BY role_name),
            'roles',ARRAY(SELECT role_id FROM platform_scoped_roles WHERE user_id={id} AND org_id={org} ORDER BY role_id),
            'direct',ARRAY(SELECT permission FROM direct_grants WHERE user_id={id} AND org_id={org} ORDER BY permission))::text
            FROM memberships WHERE user_id={id} AND org_id={org}").scalar().await?,
        "delegation"=>db::query!(tx,"SELECT json_build_object('powers',powers,'organizations',organizations)::text FROM platform_delegation WHERE user_id={id}").scalar().await?,
        "applications"=>db::query!(tx,"SELECT applications::text FROM platform_settings").scalar().await?,
        "appearance"=>db::query!(tx,"SELECT json_build_object('color',color)::text FROM platform_settings").scalar().await?,
        "catalog"=>return super::sync::preview(tx).await,
        _=>None
    };
    Ok(state
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(json!(null)))
}

pub async fn record(
    tx: &mut Transaction<'_>,
    actor: i64,
    subject: Option<i64>,
    action: &str,
    detail: Value,
) -> laravel::Result<()> {
    let detail = detail.to_string();
    db::query!(tx,"INSERT INTO platform_history(actor_id,subject_id,action,detail) VALUES({actor},{subject},{action},CAST({detail} AS jsonb))").insert().await?;
    Ok(())
}
