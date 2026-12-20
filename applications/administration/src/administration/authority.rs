//! The protected administrator cannot be delegated, demoted or edited in the UI.
//! Delegations grant individual workflows, never the right to delegate further.
use super::{Command, catalog};
use laravel::db::{self, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Authority {
    #[serde(default)]
    pub root: bool,
    #[serde(skip)]
    pub account_only: bool,
    pub powers: BTreeSet<String>,
    pub organizations: BTreeSet<i64>,
}
impl Authority {
    pub fn can(&self, power: &str) -> bool {
        self.root || self.powers.contains(power)
    }
    pub fn users(&self) -> bool {
        self.can("review") || self.can("profiles") || self.can("access")
    }
    pub fn org(&self, id: i64) -> bool {
        self.root || self.organizations.contains(&id)
    }
    pub fn permits(&self, section: &str) -> bool {
        match section {
            "home" | "security" | "profile" | "help" | "whats-new" => true,
            "staff" => !self.account_only,
            #[cfg(feature = "lending")]
            "lending" => true,
            "users" => self.users(),
            "roles" => self.can("review") || self.can("access"),
            "applications" | "appearance" => self.can("applications"),
            "organizations" => self.users() || !self.organizations.is_empty(),
            "activity" => self.can("review"),
            "authentication" | "delivery" | "troubleshooting" => self.root,
            _ => false,
        }
    }
    pub(super) fn command(&self, command: &Command) -> bool {
        match command {
            Command::Profile { .. } | Command::SetActive { .. } => self.can("profiles"),
            Command::Access { .. } => self.can("access"),
            Command::Applications { .. } | Command::Appearance { .. } => self.can("applications"),
            Command::Membership { org, .. } => self.org(*org),
            Command::RevokeSessions | Command::OwnProfile { .. } => true,
            _ => self.root,
        }
    }
}

pub async fn protected(tx: &mut Transaction<'_>, id: i64) -> laravel::Result<bool> {
    Ok(db::query!(tx,"SELECT EXISTS(SELECT FROM platform_assignments a JOIN platform_roles r ON r.id=a.role_id WHERE a.user_id={id} AND r.application='administration')").scalar().await?.unwrap_or(false))
}

pub async fn resolve(tx: &mut Transaction<'_>, actor: i64) -> laravel::Result<Option<Authority>> {
    let active: Option<bool> =
        db::query!(tx, "SELECT active FROM users WHERE id={actor} FOR SHARE")
            .scalar()
            .await?;
    if active != Some(true) {
        return Ok(None);
    }
    if protected(tx, actor).await? {
        #[derive(db::FromRow)]
        struct Grant {
            permission: String,
        }
        let grants:Vec<Grant>=db::query!(tx,"SELECT g.permission FROM platform_assignments a JOIN platform_roles r ON r.id=a.role_id JOIN platform_grants g ON g.role_id=r.id WHERE a.user_id={actor} AND r.standard AND r.application='administration' AND r.name='Platform Administrator' FOR SHARE OF a,r,g").select_as().await?;
        let complete = catalog::ADMIN_PERMISSIONS
            .iter()
            .all(|key| grants.iter().any(|g| g.permission == *key));
        return Ok(complete.then(|| Authority {
            root: true,
            ..Authority::default()
        }));
    }
    let json:Option<String>=db::query!(tx,"SELECT json_build_object('powers',powers,'organizations',organizations)::text FROM platform_delegation WHERE user_id={actor} FOR SHARE").scalar().await?;
    json.map(|s| serde_json::from_str(&s).map_err(|_| laravel::abort(500)))
        .transpose()
}
pub async fn authorize(tx: &mut Transaction<'_>, actor: i64) -> laravel::Result<Authority> {
    resolve(tx, actor).await?.ok_or_else(|| laravel::abort(403))
}

// Application members may sign in and maintain their own account.
// Administrative endpoints continue to require a complete role or delegation.
pub async fn account(tx: &mut Transaction<'_>, actor: i64) -> laravel::Result<Authority> {
    #[cfg(feature = "lending")]
    {
        Ok(workspace(tx, actor).await?.0)
    }
    #[cfg(not(feature = "lending"))]
    {
        authorize(tx, actor).await
    }
}

#[cfg(feature = "lending")]
pub async fn workspace(
    tx: &mut Transaction<'_>,
    actor: i64,
) -> laravel::Result<(Authority, Vec<super::registered::Branch>)> {
    // Use the same membership snapshot for sign-in, destinations and operations.
    let branches = super::registered::branches(tx, actor, equipment_lending::ID).await?;
    if let Some(authority) = resolve(tx, actor).await? {
        return Ok((authority, branches));
    }
    if branches.is_empty() || protected(tx, actor).await? {
        return Err(laravel::abort(403));
    }
    Ok((
        Authority {
            account_only: true,
            ..Authority::default()
        },
        branches,
    ))
}
