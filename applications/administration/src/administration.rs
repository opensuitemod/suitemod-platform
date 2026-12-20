//! Shared directory for the local administration host. No organization selector
//! grants access to this directory. Its administrator role is provisioned separately.
pub(crate) mod authority;
pub(crate) mod catalog;
pub mod history;
mod organizations;
#[cfg(feature = "lending")]
pub(crate) mod registered;
mod review;
mod sync;
pub use authority::{account, authorize};
#[cfg(not(feature = "fixtures"))]
mod bootstrap;
pub mod directory;
#[cfg(feature = "fixtures")]
pub mod seed;
use catalog::{Settings, catalog};
use laravel::db::{self, Transaction};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub fn releases(staff: bool) -> laravel::Result<Vec<Value>> {
    let mut entries: Vec<Value> =
        serde_json::from_str(include_str!("../resources/documentation/releases.json"))
            .map_err(|_| laravel::abort(500))?;
    entries.retain(|entry| match entry["module"].as_str() {
        Some("Staff") => staff,
        Some("Users" | "Access") => true,
        _ => false,
    });
    entries.sort_by(|a, b| {
        b["date"]
            .as_str()
            .cmp(&a["date"].as_str())
            .then(a["id"].as_str().cmp(&b["id"].as_str()))
    });
    Ok(entries)
}

pub async fn overview(
    user: &crate::identity::User,
    access: laravel::container::Inject<suitemod_platform_access::Access>,
    section: &str,
    record: Option<i64>,
    action: &str,
    session: &str,
) -> laravel::Result<Value> {
    use crate::{access::StaffPolicy, repository, staff};
    use laravel::auth::Authorizable;
    let actor = user.id;
    let person = record.filter(|_| section == "users");
    let role = record.filter(|_| section == "roles");
    let home = section == "home";
    let history_limit = if home { 6_i64 } else { 100_i64 };
    db::transaction(async |tx|{
        // Read the same revision that protects commands and their audit entries.
        db::query!(tx,"SELECT revision FROM platform_settings FOR SHARE").select_one().await?;
        #[cfg(feature="lending")] let (auth,memberships)=authority::workspace(tx,actor).await?;
        #[cfg(not(feature="lending"))] let auth=account(tx,actor).await?;
        if !auth.permits(section) || (section=="users" && matches!(action,"edit"|"create") && !auth.can("profiles")) || (section=="roles" && matches!(action,"edit"|"create") && !auth.root) {return Err(laravel::abort(403))}
        let timeline=(home||section=="activity") && auth.can("review");
        let audit_person=person.filter(|_| auth.can("review"));
        let payload:String=db::query!(tx,"
        SELECT json_build_object(
          'revision',s.revision,'color',s.color,'settings',s.applications,
          'people',COALESCE((SELECT json_agg(json_build_object('id',u.id,'name',u.name,'email',u.email,'active',u.active,
             'roles',ARRAY(SELECT role_id FROM platform_assignments WHERE user_id=u.id ORDER BY role_id),
             'direct',ARRAY(SELECT permission FROM platform_direct WHERE user_id=u.id ORDER BY permission)
          ) ORDER BY u.id) FROM users u WHERE u.id={person}),'[]'::json),
          'roles',COALESCE((SELECT json_agg(json_build_object('id',r.id,'name',r.name,'application',r.application,
             'standard',r.standard,'assigned',(SELECT count(*) FROM (SELECT user_id FROM platform_assignments WHERE role_id=r.id UNION SELECT user_id FROM platform_scoped_roles WHERE role_id=r.id) assigned),'permissions',ARRAY(SELECT permission FROM platform_grants WHERE role_id=r.id ORDER BY permission)
          ) ORDER BY r.id) FROM platform_roles r WHERE CAST({person} AS bigint) IS NOT NULL OR r.id={role}),'[]'::json),
          'history',COALESCE((SELECT json_agg(t) FROM (
              SELECT h.subject_id,h.detail,h.action,u.name AS actor,subject.name AS subject,to_char(h.changed_at AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI') AS occurred
              FROM platform_history h JOIN users u ON u.id=h.actor_id LEFT JOIN users subject ON subject.id=h.subject_id
              WHERE {timeline} OR h.subject_id={audit_person} ORDER BY h.id DESC LIMIT {history_limit}
          ) t),'[]'::json)
        )::text FROM platform_settings s").scalar().await?.ok_or_else(||laravel::abort(500))?;
        let mut model:Value=serde_json::from_str(&payload).map_err(|_|laravel::abort(500))?;
        model["authority"]=json!(auth);
        let pages=["home","users","organizations","roles","activity","applications","appearance","profile","security","authentication","troubleshooting"];
        model["pages"]=json!(pages.into_iter().filter(|id|auth.permits(id)).collect::<Vec<_>>());
        model["fixtures"]=json!(cfg!(feature="fixtures"));
        model["apps"]=catalog::presentation();
        model["settings"]=json!(catalog::installed(&model["settings"]));
        if auth.account_only {model["apps"]=json!([]);model["settings"]=json!({});}
        if section=="organizations"||person.is_some(){
            model["organizations"]=organizations::directory(tx,&auth).await?;
        }
        if section=="organizations"&&let Some(org)=record{
            model["organization"]=organizations::members(tx,org,&auth).await?;
        }
        if section=="applications"&&auth.root{model["sync"]=sync::preview(tx).await?;}
        if let Some(id)=person{review::project(tx,access.clone(),id,&mut model).await?;}
        if matches!(section,"security"|"profile"){
            model["security"]=crate::security::status(tx,actor,session).await?;
        }
        if section=="profile"{
            model["assignments"]=review::personal(tx, actor).await?;
        }
        if section=="delivery"{model["delivery"]=crate::security::delivery::report(tx).await?;}
        if section=="authentication"{model["authentication"]=crate::security::settings::status();}
        if section=="troubleshooting"{model["operations"]=crate::operations::report(tx).await?;}
        if auth.root && section=="users" && action=="view" && let Some(id)=person{
            model["invitation"]=crate::security::delivery::invitation(tx,id).await?;
        }
        model["unread"]=json!(crate::notifications::unread(tx,actor).await?);
        model["actor"]=json!(actor);
        model["actorName"]=json!(user.name);
        let contexts=repository::contexts(tx,access,actor,None).await?;
        let orgs=if auth.permits("staff"){staff::choices(user,&contexts).await?}else{vec![]};
        // Only the dashboard delivers a notice. Concurrent visits share one receipt.
        if home && auth.root && let Some(release)=releases(!orgs.is_empty())?.first(){
            let key=release["id"].as_str().ok_or_else(||laravel::abort(500))?;
            let delivered:Option<String>=db::query!(tx,"INSERT INTO guidance_notices(actor_id,panel,release_id) VALUES({actor},'administration',{key}) ON CONFLICT DO NOTHING RETURNING release_id").scalar().await?;
            if delivered.is_some(){model["release"]=release.clone();}
        }
        let mut destinations=vec![json!({"id":"administration","label":"Administration","href":"/administration/home"})];
        if cfg!(feature="fixtures") && let Some(first)=orgs.first(){
            destinations.push(json!({"id":"staff","label":"Staff directory","href":format!("/staff/{}",first.id)}));
        }
        #[cfg(feature="lending")]
        {
            model["personalLoans"]=json!(!memberships.is_empty());
            let branches=crate::lending::choices(&memberships);
            if let Some(first)=branches.first(){
                destinations.push(json!({"id":"lending","label":"Equipment lending","href":format!("/lending/{}",first.id)}));
            }
            if section=="lending"{model["lending"]=crate::lending::project(tx,record.ok_or_else(||laravel::abort(404))?,&branches).await?;}
            if section=="profile"{model["loans"]=crate::lending::personal(tx,actor,&memberships).await?;}
        }
        model["destinations"]=json!(destinations);
        if section=="staff" {
            let org=record.ok_or_else(||laravel::abort(404))?;
            let ctx=contexts.get(&org).ok_or_else(||laravel::abort(404))?;
            user.authorize(StaffPolicy::view,ctx).await?;
            let export=user.can(StaffPolicy::export,ctx).await?;
            let rows=repository::staff(tx,org).await?;
            model["staff"]=json!({"org":org,"organizations":orgs,"rows":rows,"export":export});
        }
        Ok(model)
    }).await
}

#[derive(Deserialize)]
pub struct Change {
    revision: i64,
    #[serde(flatten)]
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Organization {
        id: Option<i64>,
        name: String,
        active: bool,
        export: bool,
    },
    Membership {
        org: i64,
        member: organizations::Member,
    },
    Delegate {
        id: i64,
        powers: BTreeSet<String>,
        organizations: BTreeSet<i64>,
    },
    RevokeSessions,
    OwnProfile {
        name: String,
    },
    Sync,
    Profile {
        id: Option<i64>,
        name: String,
        email: String,
        active: bool,
        password: Option<String>,
    },
    SetActive {
        id: i64,
        active: bool,
    },
    Access {
        id: i64,
        roles: BTreeSet<i64>,
        direct: BTreeSet<String>,
    },
    Role {
        id: Option<i64>,
        name: String,
        application: String,
    },
    Permissions {
        id: i64,
        permissions: BTreeSet<String>,
    },
    Applications {
        settings: Settings,
    },
    Appearance {
        color: String,
    },
    DeleteRole {
        id: i64,
    },
}

fn invalid<T>() -> laravel::Result<T> {
    Err(laravel::abort(422))
}

async fn editable_user(tx: &mut Transaction<'_>, actor: i64, id: i64) -> laravel::Result<()> {
    let found: Option<bool> = db::query!(
        tx,
        "SELECT NOT EXISTS(
        SELECT FROM platform_assignments a JOIN platform_roles r ON r.id=a.role_id
        WHERE a.user_id=u.id AND r.application='administration')
        AND NOT EXISTS(SELECT FROM platform_delegation WHERE user_id=u.id) FROM users u WHERE u.id={id} FOR UPDATE"
    )
    .scalar()
    .await?;
    if !found.ok_or_else(|| laravel::abort(404))? || id == actor {
        return Err(laravel::abort(403));
    }
    Ok(())
}

/// Existing assignments for an absent package can be kept or revoked, but
/// may not be copied to another user, branch or installation-wide scope.
async fn check_roles(
    tx: &mut Transaction<'_>,
    user: i64,
    organization: Option<i64>,
    proposed: &BTreeSet<i64>,
) -> laravel::Result<()> {
    if proposed.is_empty() {
        return Ok(());
    }
    #[derive(db::FromRow)]
    struct Assignment {
        application: String,
        assigned: bool,
    }
    let ids = json!(proposed).to_string();
    let rows: Vec<Assignment> = db::query!(tx, "SELECT r.application,
        CASE WHEN CAST({organization} AS bigint) IS NULL THEN
            EXISTS(SELECT FROM platform_assignments a WHERE a.user_id={user} AND a.role_id=r.id)
        ELSE
            EXISTS(SELECT FROM platform_scoped_roles a WHERE a.user_id={user} AND a.org_id={organization} AND a.role_id=r.id)
        END AS assigned
        FROM platform_roles r WHERE r.id IN
        (SELECT jsonb_array_elements_text(CAST({ids} AS jsonb))::bigint) FOR SHARE OF r")
        .select_as().await?;
    if rows.len() != proposed.len()
        || rows.iter().any(|role| {
            role.application == "administration"
                || (!role.assigned && !catalog().iter().any(|app| app.id == role.application))
        })
    {
        return Err(laravel::abort(403));
    }
    Ok(())
}

async fn editable_role(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<String> {
    let app: Option<String> = db::query!(
        tx,
        "SELECT application FROM platform_roles
        WHERE id={id} AND NOT standard AND application<>'administration' FOR UPDATE"
    )
    .scalar()
    .await?;
    app.ok_or_else(|| laravel::abort(403))
}

fn valid_name(name: &str) -> bool {
    (2..=100).contains(&name.chars().count()) && !name.chars().any(char::is_control)
}

async fn execute(
    tx: &mut Transaction<'_>,
    actor: i64,
    command: Command,
    auth: &authority::Authority,
    session: &str,
    created: &mut Option<i64>,
) -> laravel::Result<(Option<i64>, &'static str)> {
    match command {
        Command::Organization {
            id,
            name,
            active,
            export,
        } => {
            *created = Some(organizations::organization(tx, id, &name, active, export).await?);
            Ok((None, "Saved organization"))
        }
        Command::Membership { org, member } => {
            let id = member.id;
            organizations::membership(tx, actor, org, member, auth).await?;
            Ok((Some(id), "Updated membership"))
        }
        Command::Delegate {
            id,
            powers,
            organizations,
        } => {
            if id == actor || authority::protected(tx, id).await? {
                return Err(laravel::abort(403));
            }
            if powers.iter().any(|p| {
                !matches!(
                    p.as_str(),
                    "profiles" | "access" | "applications" | "review" | "recovery"
                )
            }) {
                return invalid();
            }
            let valid: Option<bool> =
                db::query!(tx, "SELECT active FROM users WHERE id={id} FOR UPDATE")
                    .scalar()
                    .await?;
            if valid.is_none() {
                return invalid();
            }
            for &org in &organizations {
                let known: Option<i64> =
                    db::query!(tx, "SELECT id FROM organizations WHERE id={org}")
                        .scalar()
                        .await?;
                if known.is_none() {
                    return invalid();
                }
            }
            db::query!(tx, "DELETE FROM platform_delegation WHERE user_id={id}")
                .delete()
                .await?;
            if !powers.is_empty() || !organizations.is_empty() {
                if valid != Some(true) {
                    return invalid();
                }
                let rights = json!(powers).to_string();
                let scope = json!(organizations).to_string();
                db::query!(tx,"INSERT INTO platform_delegation VALUES({id},CAST({rights} AS jsonb),CAST({scope} AS jsonb))").insert().await?;
            }
            crate::security::revoke_sessions(tx, id).await?;
            Ok((Some(id), "Updated administrative responsibilities"))
        }
        Command::RevokeSessions => {
            db::query!(
                tx,
                "DELETE FROM sessions WHERE user_id={actor} AND id<>{session}"
            )
            .delete()
            .await?;
            Ok((Some(actor), "Signed out other sessions"))
        }
        Command::OwnProfile { name } => {
            let name = name.trim();
            if !valid_name(name) {
                return invalid();
            }
            db::query!(
                tx,
                "UPDATE users SET name={name},updated_at=now() WHERE id={actor}"
            )
            .update()
            .await?;
            Ok((Some(actor), "Updated own display name"))
        }
        Command::Sync => {
            sync::apply(tx).await?;
            Ok((None, "Synchronized standard roles"))
        }

        Command::Profile {
            id,
            name,
            email,
            active,
            password,
        } => {
            let name = name.trim();
            let email = email.trim().to_lowercase();
            if !valid_name(name)
                || email.len() > 254
                || email.contains(char::is_whitespace)
                || !email.split_once('@').is_some_and(|(local, domain)| {
                    !local.is_empty() && domain.contains('.') && !domain.contains('@')
                })
            {
                return invalid();
            }
            if let Some(target) = id {
                editable_user(tx, actor, target).await?;
            }
            let duplicate: Option<i64> =
                db::query!(tx, "SELECT id FROM users WHERE lower(email)={email}")
                    .scalar()
                    .await?;
            if duplicate.is_some() && duplicate != id {
                return Err(laravel::abort(409));
            }
            match id {
                None => {
                    let invite = password.is_none();
                    if !invite && (!cfg!(feature = "fixtures") || !auth.root) {
                        return invalid();
                    }
                    let password = password.unwrap_or_else(crate::security::random_token);
                    if !(12..=128).contains(&password.len()) {
                        return invalid();
                    }
                    let hash = laravel::hash::make(password).await?;
                    let digest = hash.as_str();
                    let new_id:Option<i64>=db::query!(tx,"INSERT INTO users(name,email,active,password) VALUES({name},{email},{active},{digest}) RETURNING id").scalar().await?;
                    if invite {
                        crate::security::issue(
                            tx,
                            new_id.ok_or_else(|| laravel::abort(500))?,
                            "invite",
                        )
                        .await?;
                    }
                    Ok((
                        new_id,
                        if invite {
                            "Invited account"
                        } else {
                            "Created account"
                        },
                    ))
                }
                Some(target) => {
                    let changed: Option<bool> =
                        db::query!(tx, "SELECT email<>{email} FROM users WHERE id={target}")
                            .scalar()
                            .await?;
                    if changed == Some(true) {
                        if !auth.root {
                            return Err(laravel::abort(403));
                        }
                        crate::security::clear_email(tx, target).await?;
                    }
                    if !active {
                        crate::security::invalidate(tx, target).await?;
                    }
                    db::query!(tx,"UPDATE users SET name={name},email={email},active={active},remember_token=NULL,updated_at=now() WHERE id={target}").update().await?;
                    Ok((id, "Updated profile"))
                }
            }
        }
        Command::SetActive { id, active } => {
            editable_user(tx, actor, id).await?;
            if !active {
                crate::security::invalidate(tx, id).await?;
            }
            let changed = db::query!(
                tx,
                "UPDATE users SET active={active}, remember_token=NULL, updated_at=now()
               WHERE id={id} AND active<>{active}"
            )
            .update()
            .await?;
            if changed == 0 {
                return Err(laravel::abort(409));
            }
            Ok((
                Some(id),
                if active {
                    "Reactivated account"
                } else {
                    "Deactivated account"
                },
            ))
        }
        Command::Access { id, roles, direct } => {
            editable_user(tx, actor, id).await?;
            let current: String = db::query!(tx, "SELECT to_json(ARRAY(SELECT permission FROM platform_direct WHERE user_id={id}))::text")
                .scalar().await?.ok_or_else(||laravel::abort(500))?;
            let current: BTreeSet<String> =
                serde_json::from_str(&current).map_err(|_| laravel::abort(500))?;
            if !auth.root && current != direct {
                return Err(laravel::abort(403));
            }
            if roles.len() > 100
                || direct.difference(&current).any(|p| {
                    !catalog().iter().any(|app| {
                        app.id != "administration" && app.permissions.contains(&p.as_str())
                    })
                })
            {
                return invalid();
            }
            check_roles(tx, id, None, &roles).await?;
            db::query!(tx, "DELETE FROM platform_assignments WHERE user_id={id}")
                .delete()
                .await?;
            for role in roles {
                db::query!(tx, "INSERT INTO platform_assignments VALUES({id},{role})")
                    .insert()
                    .await?;
            }
            db::query!(tx, "DELETE FROM platform_direct WHERE user_id={id}")
                .delete()
                .await?;
            for key in direct {
                db::query!(tx, "INSERT INTO platform_direct VALUES({id},{key})")
                    .insert()
                    .await?;
            }
            Ok((Some(id), "Updated roles and direct permissions"))
        }
        Command::Role {
            id,
            name,
            application,
        } => {
            let name = name.trim();
            if !valid_name(name)
                || !catalog()
                    .iter()
                    .any(|app| app.id == application && app.id != "administration")
            {
                return invalid();
            }
            let duplicate: Option<i64> = db::query!(
                tx,
                "SELECT id FROM platform_roles WHERE lower(name)=lower({name})"
            )
            .scalar()
            .await?;
            if duplicate.is_some() && duplicate != id {
                return Err(laravel::abort(409));
            }
            if let Some(target) = id {
                if editable_role(tx, target).await? != application {
                    return invalid();
                }
                db::query!(
                    tx,
                    "UPDATE platform_roles SET name={name} WHERE id={target}"
                )
                .update()
                .await?;
                Ok((None, "Renamed role"))
            } else {
                *created=db::query!(
                    tx,
                    "INSERT INTO platform_roles(name,application) VALUES({name},{application}) RETURNING id"
                )
                .scalar()
                .await?;
                Ok((None, "Created role"))
            }
        }
        Command::Permissions { id, permissions } => {
            let application = editable_role(tx, id).await?;
            let app = catalog()
                .iter()
                .find(|a| a.id == application)
                .ok_or_else(|| laravel::abort(422))?;
            if permissions
                .iter()
                .any(|key| !app.permissions.contains(&key.as_str()))
            {
                return invalid();
            }
            db::query!(tx, "DELETE FROM platform_grants WHERE role_id={id}")
                .delete()
                .await?;
            for key in permissions {
                db::query!(tx, "INSERT INTO platform_grants VALUES({id},{key})")
                    .insert()
                    .await?;
            }
            Ok((None, "Updated role permissions"))
        }
        Command::DeleteRole { id } => {
            editable_role(tx, id).await?;
            let used: Option<i64> = db::query!(
                tx,
                "SELECT user_id FROM platform_assignments WHERE role_id={id} UNION ALL SELECT user_id FROM platform_scoped_roles WHERE role_id={id} LIMIT 1"
            )
            .scalar()
            .await?;
            if used.is_some() {
                return Err(laravel::abort(409));
            }
            db::query!(tx, "DELETE FROM platform_grants WHERE role_id={id}")
                .delete()
                .await?;
            db::query!(tx, "DELETE FROM platform_roles WHERE id={id}")
                .delete()
                .await?;
            Ok((None, "Deleted unused role"))
        }
        Command::Applications { settings } => {
            catalog::validate(&settings)?;
            let stored: String = db::query!(tx, "SELECT applications::text FROM platform_settings")
                .scalar()
                .await?
                .ok_or_else(|| laravel::abort(500))?;
            let existing = serde_json::from_str(&stored).map_err(|_| laravel::abort(500))?;
            let value = serde_json::to_string(&catalog::merge(existing, settings))
                .map_err(|_| laravel::abort(422))?;
            db::query!(
                tx,
                "UPDATE platform_settings SET applications=CAST({value} AS jsonb)"
            )
            .update()
            .await?;
            Ok((None, "Updated applications and modules"))
        }
        Command::Appearance { color } => {
            if color.len() != 7
                || !color.starts_with('#')
                || !color[1..].chars().all(|ch| ch.is_ascii_hexdigit())
            {
                return invalid();
            }
            db::query!(tx, "UPDATE platform_settings SET color={color}")
                .update()
                .await?;
            Ok((None, "Updated appearance"))
        }
    }
}

pub async fn save(actor: i64, change: Change, session: &str) -> laravel::Result<()> {
    db::transaction(async |tx| {
        let revision: Option<i64> =
            db::query!(tx, "SELECT revision FROM platform_settings FOR UPDATE")
                .scalar()
                .await?;
        let auth = account(tx, actor).await?;
        if !auth.command(&change.command) {
            return Err(laravel::abort(403));
        }
        if revision != Some(change.revision) {
            return Err(laravel::abort(409));
        }
        let (kind, id, org) = history::target(&change.command);
        let before = history::snapshot(tx, kind, id, org).await?;
        let mut created = None;
        let (subject, action) =
            execute(tx, actor, change.command, &auth, session, &mut created).await?;
        let org = if kind == "organization" { created } else { org };
        let id = if kind == "role" {
            id.or(created)
        } else {
            subject
        };
        let after = history::snapshot(tx, kind, id, org).await?;
        if let Some(target) = subject
            && target != actor
            && before != after
        {
            crate::notifications::access_change(tx, target, kind).await?;
        }
        db::query!(tx, "UPDATE platform_settings SET revision=revision+1")
            .update()
            .await?;
        history::record(
            tx,
            actor,
            subject,
            action,
            json!({"kind":kind,"target":id,"organization":org,"before":before,"after":after}),
        )
        .await
    })
    .await
}
