use super::{authority::Authority, check_roles, editable_user, invalid, valid_name};
use laravel::db::{self, Transaction};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub async fn directory(tx: &mut Transaction<'_>, auth: &Authority) -> laravel::Result<Value> {
    let all = auth.users();
    let scope = json!(auth.organizations).to_string();
    let data:String=db::query!(tx,"SELECT COALESCE(json_agg(json_build_object(
        'id',o.id,'name',o.name,'active',o.active,'export',o.export,
        'members',(SELECT count(*) FROM memberships WHERE org_id=o.id AND active)
        ) ORDER BY o.name),'[]')::text FROM organizations o WHERE {all} OR o.id IN (SELECT jsonb_array_elements_text(CAST({scope} AS jsonb))::bigint)").scalar().await?.ok_or_else(||laravel::abort(500))?;
    serde_json::from_str(&data).map_err(|_| laravel::abort(500))
}

pub async fn members(
    tx: &mut Transaction<'_>,
    org: i64,
    auth: &Authority,
) -> laravel::Result<Value> {
    if !auth.users() && !auth.org(org) {
        return Err(laravel::abort(403));
    }
    let data:Option<String>=db::query!(tx,"SELECT json_build_object(
        'roles',ARRAY(SELECT DISTINCT role_name FROM role_grants WHERE org_id={org} ORDER BY role_name),
        'members',ARRAY(SELECT json_build_object('id',u.id,'name',u.name,'active',m.active,
            'eligible',m.eligible,'protected', EXISTS(SELECT FROM platform_assignments a JOIN platform_roles r ON r.id=a.role_id WHERE a.user_id=u.id AND r.application='administration') OR EXISTS(SELECT FROM platform_delegation WHERE user_id=u.id),
            'roles',ARRAY(SELECT role_name FROM member_roles WHERE org_id=m.org_id AND user_id=m.user_id ORDER BY role_name),
            'scoped',ARRAY(SELECT role_id FROM platform_scoped_roles WHERE org_id=m.org_id AND user_id=m.user_id ORDER BY role_id),
            'direct',ARRAY(SELECT permission FROM direct_grants WHERE org_id=m.org_id AND user_id=m.user_id ORDER BY permission))
            FROM memberships m JOIN users u ON u.id=m.user_id WHERE m.org_id={org} ORDER BY u.name,u.id),
        'options',ARRAY(SELECT json_build_object('id',id,'name',name,'application',application) FROM platform_roles WHERE application<>'administration' ORDER BY name)
        )::text FROM organizations WHERE id={org}").scalar().await?;
    serde_json::from_str(&data.ok_or_else(|| laravel::abort(404))?).map_err(|_| laravel::abort(500))
}

pub async fn organization(
    tx: &mut Transaction<'_>,
    id: Option<i64>,
    name: &str,
    active: bool,
    export: bool,
) -> laravel::Result<i64> {
    let name = name.trim();
    if !valid_name(name) {
        return invalid();
    }
    let previous: Option<i64> = db::query!(
        tx,
        "SELECT id FROM organizations WHERE lower(name)=lower({name})"
    )
    .scalar()
    .await?;
    if previous.is_some() && previous != id {
        return Err(laravel::abort(409));
    }
    let id=match id{
        Some(org)=>db::query!(tx,"UPDATE organizations SET name={name}, active={active},export={export},revision=revision+1 WHERE id={org} AND (NOT {export} OR (directory AND reports)) RETURNING id").scalar().await?,
        None=>db::query!(tx,"INSERT INTO organizations(id,name,active,export) SELECT COALESCE(max(id),0)+1,{name},{active},{export} FROM organizations RETURNING id").scalar().await?
    }.ok_or_else(||laravel::abort(422))?;
    Ok(id)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Member {
    pub id: i64,
    pub active: bool,
    pub roles: BTreeSet<String>,
    pub direct: BTreeSet<String>,
    pub scoped: BTreeSet<i64>,
}
pub async fn membership(
    tx: &mut Transaction<'_>,
    actor: i64,
    org: i64,
    person: Member,
    auth: &Authority,
) -> laravel::Result<()> {
    let Member {
        id,
        active,
        roles,
        direct,
        scoped,
    } = person;
    editable_user(tx, actor, id).await?;
    let exists: Option<i64> =
        db::query!(tx, "SELECT id FROM organizations WHERE id={org} FOR UPDATE")
            .scalar()
            .await?;
    if exists.is_none() {
        return Err(laravel::abort(404));
    }
    let current: Option<i64> = db::query!(
        tx,
        "SELECT user_id FROM memberships WHERE org_id={org} AND user_id={id} FOR UPDATE"
    )
    .scalar()
    .await?;
    // Scoped managers may suspend or restore existing membership only.
    if !auth.root {
        if current.is_none() || !roles.is_empty() || !direct.is_empty() || !scoped.is_empty() {
            return Err(laravel::abort(403));
        }
        db::query!(tx,"UPDATE memberships SET active={active},revision=revision+1 WHERE org_id={org} AND user_id={id}").update().await?;
        return Ok(());
    }
    if !cfg!(feature = "fixtures") && (!roles.is_empty() || !direct.is_empty()) {
        return invalid();
    }
    if roles.len() + scoped.len() > 100
        || direct.iter().any(|p| {
            !matches!(
                p.as_str(),
                "enter staff" | "export staff" | "manage staff exports"
            )
        })
    {
        return invalid();
    }
    check_roles(tx, id, Some(org), &scoped).await?;
    db::query!(tx,"INSERT INTO memberships(org_id,user_id,active) VALUES({org},{id},{active}) ON CONFLICT(org_id,user_id) DO UPDATE SET active=EXCLUDED.active,revision=memberships.revision+1").insert().await?;
    db::query!(
        tx,
        "DELETE FROM member_roles WHERE org_id={org} AND user_id={id}"
    )
    .delete()
    .await?;
    db::query!(tx,"DELETE FROM direct_grants WHERE org_id={org} AND user_id={id} AND permission IN ('enter staff','export staff','manage staff exports')").delete().await?;
    db::query!(
        tx,
        "DELETE FROM platform_scoped_roles WHERE org_id={org} AND user_id={id}"
    )
    .delete()
    .await?;
    for role in roles {
        let found: Option<String> = db::query!(
            tx,
            "SELECT role_name FROM role_grants WHERE org_id={org} AND role_name={role} LIMIT 1"
        )
        .scalar()
        .await?;
        if found.is_none() {
            return invalid();
        }
        db::query!(tx, "INSERT INTO member_roles VALUES({org},{id},{role})")
            .insert()
            .await?;
    }
    for p in direct {
        db::query!(tx, "INSERT INTO direct_grants VALUES({org},{id},{p})")
            .insert()
            .await?;
    }
    for role in scoped {
        db::query!(
            tx,
            "INSERT INTO platform_scoped_roles VALUES({org},{id},{role})"
        )
        .insert()
        .await?;
    }
    Ok(())
}
