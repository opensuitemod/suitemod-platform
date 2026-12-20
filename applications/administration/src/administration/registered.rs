//! Request-local adapter from the shared directory to a registered application's policy.
//! Administration writes take the settings lock exclusively before changing grants.
use super::catalog;
use laravel::db::{self, Transaction};
use std::{borrow::Cow, convert::Infallible};
use suitemod_platform_access::{Directory, Grants, Lookup, Membership, Permission};
use suitemod_platform_core::Configuration;

pub struct Branch {
    pub id: i64,
    pub name: String,
    app: &'static str,
    actor: i64,
    grants: Grants,
    settings: Configuration,
}

impl Directory for Branch {
    type UserId = i64;
    type OrganizationId = i64;
    type Error = Infallible;

    fn lookup(&self, user: &i64, org: &i64, app: &str) -> Lookup<'_, i64, i64, Infallible> {
        if (*user, *org, app) != (self.actor, self.id, self.app) {
            return Ok(None);
        }
        Ok(Some(Membership {
            user: *user,
            organization: *org,
            application: app.into(),
            active: true,
            eligible: true,
            configuration: Cow::Borrowed(&self.settings),
            grants: self.grants.clone(),
        }))
    }
}
impl Branch {
    pub fn can(&self, action: impl Permission) -> bool {
        catalog::access()
            .authorize(self, &self.actor, &self.id, self.app, action)
            .is_ok()
    }
}

/// Return only organizations the actor can enter. A central role is never
/// sufficient without an active membership and an explicit application grant.
pub async fn branches(
    tx: &mut Transaction<'_>,
    actor: i64,
    app: &'static str,
) -> laravel::Result<Vec<Branch>> {
    let raw: String = db::query!(
        tx,
        "SELECT applications::text FROM platform_settings FOR SHARE"
    )
    .scalar()
    .await?
    .ok_or_else(|| laravel::abort(403))?;
    let settings =
        catalog::configuration(&serde_json::from_str(&raw).map_err(|_| laravel::abort(500))?);
    if !catalog::access().platform().is_enabled(&settings, app) {
        return Ok(vec![]);
    }
    #[derive(db::FromRow)]
    struct Row {
        id: i64,
        name: String,
        permissions: String,
    }
    let rows:Vec<Row>=db::query!(tx,"SELECT o.id,o.name,to_json(ARRAY(
            SELECT permission FROM platform_direct WHERE user_id={actor}
            UNION SELECT g.permission FROM platform_grants g JOIN platform_roles r ON r.id=g.role_id
            WHERE r.application={app} AND (
                EXISTS(SELECT FROM platform_assignments a WHERE a.user_id={actor} AND a.role_id=r.id)
                OR EXISTS(SELECT FROM platform_scoped_roles s WHERE s.user_id={actor} AND s.role_id=r.id AND s.org_id=o.id)
            )
        ))::text AS permissions FROM organizations o
        JOIN memberships m ON m.org_id=o.id JOIN users u ON u.id=m.user_id
        WHERE u.id={actor} AND u.active AND m.active AND m.eligible AND o.active
        ORDER BY o.name,o.id FOR SHARE OF o,m,u").select_as().await?;
    let mut result = Vec::new();
    for row in rows {
        let grants = Grants {
            direct: serde_json::from_str(&row.permissions).map_err(|_| laravel::abort(500))?,
            ..Default::default()
        };
        let branch = Branch {
            id: row.id,
            name: row.name,
            actor,
            app,
            settings: settings.clone(),
            grants,
        };
        if catalog::access()
            .enter(&branch, &actor, &branch.id, app)
            .is_ok()
        {
            result.push(branch);
        }
    }
    Ok(result)
}
