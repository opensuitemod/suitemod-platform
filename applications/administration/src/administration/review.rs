use super::{authority, catalog};
use crate::{access::StaffPolicy, repository};
use laravel::{
    container::Inject,
    db::{self, Transaction},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use suitemod_platform_access::Access;

pub async fn project(
    tx: &mut Transaction<'_>,
    access: Inject<Access>,
    id: i64,
    model: &mut Value,
) -> laravel::Result<()> {
    if model["people"].as_array().is_none_or(Vec::is_empty) {
        return Ok(());
    }

    let admin = authority::resolve(tx, id).await?;
    model["restricted"] = json!(admin.is_some());
    model["protected"] = json!(authority::protected(tx, id).await?);
    if model["authority"]["root"] == true && !model["protected"].as_bool().unwrap_or(false) {
        model["delegation"] = json!(admin);
    }
    model["review"] = decisions(model, admin.is_some(), &[], None);
    // Fetch every scoped assignment once, even when the person has many memberships.
    #[derive(db::FromRow)]
    struct Scoped {
        org_id: i64,
        role_id: i64,
    }
    let rows:Vec<Scoped>=db::query!(tx,"SELECT org_id,role_id FROM platform_scoped_roles WHERE user_id={id} ORDER BY org_id,role_id").select_as().await?;
    let mut by_org = std::collections::BTreeMap::<i64, Vec<Value>>::new();
    for row in rows {
        by_org
            .entry(row.org_id)
            .or_default()
            .push(json!(row.role_id));
    }
    let mut organizations = vec![];
    for ctx in repository::contexts(tx, access, id, None).await?.values() {
        let entry = StaffPolicy::can_view(id, ctx);
        let export = StaffPolicy::can_export(id, ctx);
        let reason = if !ctx.active {
            "Inactive account or membership"
        } else if !ctx.eligible {
            "Ineligible membership"
        } else if !ctx.settings.applications["staff"] {
            "Organization disabled"
        } else if !ctx.settings.modules["staff"]["directory"] {
            "Directory disabled"
        } else if !entry {
            "Missing entry permission"
        } else {
            ""
        };
        let roles = by_org.remove(&ctx.org).unwrap_or_default();
        let scoped: Vec<_> = model["roles"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| roles.contains(&r["id"]))
            .map(|r| &r["name"])
            .collect();
        let membership = if !ctx.active {
            "Inactive account or membership"
        } else if !ctx.eligible {
            "Ineligible membership"
        } else if !ctx.settings.applications["staff"] {
            "Organization disabled"
        } else {
            ""
        };
        let decisions = if roles.is_empty() {
            json!([])
        } else {
            decisions(model, false, &roles, Some(membership))
        };
        organizations.push(json!({"id":ctx.org,"name":ctx.name,"reason":reason,"export":export,
            "exportReason":if !entry{reason}else if !ctx.settings.modules["staff"]["export"]||!ctx.settings.modules["staff"]["reports"]{"Export module disabled"}else if !export{"Missing export permission"}else{""},
            "direct":ctx.grants.direct,"roles":ctx.grants.roles,"scoped":scoped,"decisions":decisions,"membership":membership}));
    }
    model["memberships"] = json!(organizations);
    Ok(())
}

// Organization grants may add to a global role. They never affect a different
// membership or confer Platform administration.
fn decisions(model: &Value, admin: bool, scoped: &[Value], org_reason: Option<&str>) -> Value {
    let active = model["people"][0]["active"] == true;
    let roles = model["people"][0]["roles"].as_array().unwrap();

    let direct = &model["people"][0]["direct"];
    let mut review = vec![];
    for app in catalog() {
        if org_reason.is_some()
            && (app.id == "administration"
                || !model["roles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r["application"] == app.id && scoped.contains(&r["id"])))
        {
            continue;
        }
        let sources: Vec<_> = model["roles"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| {
                r["application"] == app.id
                    && (roles.contains(&r["id"]) || scoped.contains(&r["id"]))
            })
            .collect();
        let direct: Vec<_> = direct
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .filter(|p| app.permissions.contains(p))
            .collect();
        let mut keys: BTreeSet<_> = direct.iter().copied().collect();
        for r in &sources {
            keys.extend(
                r["permissions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str),
            );
        }
        let is_admin = app.id == "administration";
        let reason = if !active {
            "Account inactive"
        } else if let Some(blocked) = org_reason.filter(|value| !value.is_empty()) {
            blocked
        } else if model["settings"][app.id]["enabled"] != true {
            "Application disabled"
        } else if is_admin && !admin {
            "No administrative authority"
        } else if !is_admin && !keys.contains(app.entry) {
            "Missing entry permission"
        } else {
            ""
        };
        if !keys.is_empty() || (is_admin && admin) {
            let modules = catalog::effective_modules(app.id, &model["settings"][app.id]["modules"]);
            let actions:Vec<_>=keys.iter().map(|key|{
                let blocked=app.requirements.iter().find(|(permission,_)|permission==key).is_some_and(|(_,m)|modules.get(*m) != Some(&true));
                json!({"key":key,"reason":if !reason.is_empty(){reason}else if blocked{"Module disabled"}else{""}})
            }).collect();
            review.push(json!({"name":app.label,"reason":reason,"sources":sources,"direct":direct,"actions":actions}));
        }
    }

    json!(review)
}

#[cfg(all(test, feature = "fixtures"))]
mod tests {
    use super::*;
    #[test]
    fn local_entry_combines_with_global_action_only_in_its_own_membership() {
        let mut model = json!({"settings":super::super::catalog::defaults(),"people":[{"roles":[],"direct":["count stock"],"active":true}],
            "roles":[{"id":7,"name":"Local entry","application":"inventory","permissions":["enter inventory"]}]});
        assert_eq!(
            decisions(&model, false, &[], None)[0]["reason"],
            "Missing entry permission"
        );
        let local = [json!(7)];
        let own = decisions(&model, false, &local, Some(""));
        assert_eq!(own[0]["reason"], "");
        assert_eq!(
            own[0]["actions"][0],
            json!({"key":"count stock","reason":""})
        );
        assert_eq!(decisions(&model, false, &[], Some("")), json!([]));
        assert_eq!(
            decisions(&model, false, &local, Some("Suspended"))[0]["reason"],
            "Suspended"
        );
        model["settings"]["inventory"]["modules"]["warehouses"] = json!(false);
        assert_eq!(
            decisions(&model, false, &local, Some(""))[0]["actions"][0]["reason"],
            "Module disabled"
        );
        model["settings"]["inventory"]["modules"]["warehouses"] = json!(true);
        model["settings"]["inventory"]["modules"]["counts"] = json!(false);
        assert_eq!(
            decisions(&model, false, &local, Some(""))[0]["actions"][0]["reason"],
            "Module disabled"
        );
    }
}

/// Only the signed-in person's assignments. No directory or audit permissions required.
pub(super) async fn personal(tx: &mut Transaction<'_>, actor: i64) -> laravel::Result<Value> {
    let mut own = super::history::snapshot(tx, "access", Some(actor), None).await?;
    let memberships: String = db::query!(tx,
        "SELECT COALESCE(json_agg(json_build_object(
            'name',o.name,'active',m.active AND o.active,
            'roles',ARRAY(SELECT r.name FROM platform_scoped_roles a JOIN platform_roles r ON r.id=a.role_id
                WHERE a.org_id=o.id AND a.user_id={actor} ORDER BY r.name),
            'staff',ARRAY(SELECT role_name FROM member_roles WHERE org_id=o.id AND user_id={actor} ORDER BY role_name),
            'direct',ARRAY(SELECT permission FROM direct_grants WHERE org_id=o.id AND user_id={actor} ORDER BY permission)
        ) ORDER BY o.name),'[]')::text FROM memberships m JOIN organizations o ON m.org_id=o.id WHERE m.user_id={actor}"
    ).scalar().await?.ok_or_else(||laravel::abort(500))?;
    own["memberships"] = serde_json::from_str(&memberships).map_err(|_| laravel::abort(500))?;
    Ok(own)
}
