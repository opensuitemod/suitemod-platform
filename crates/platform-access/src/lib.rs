//! Optional, framework-independent authorization for Suitemod Platform.
//!
//! Register trusted policies at startup. Supply a [`Directory`] that reads a
//! current membership for each decision. The host authenticates the caller,
//! scopes records and coordinates protected writes with its data store.

#![deny(missing_docs)]

pub mod catalog;
mod identity;
mod policy;

use std::collections::BTreeMap;
use std::fmt;
use suitemod_platform_core::{Availability, Platform};

pub use identity::{Directory, Grants, Lookup, Membership};
pub use policy::{Permission, Policy, PolicyError};

/// Internal diagnostics for a denied decision. Avoid exposing these details
/// to unauthenticated callers.
#[derive(Debug, PartialEq, Eq)]
pub enum AccessError<E> {
    /// No registered policy covers this application.
    NoPolicy,
    /// The directory could not return a trustworthy answer.
    Directory(E),
    /// This user has no membership in the selected organization.
    NoMembership,
    /// The directory returned data for another identity, organization or application.
    MismatchedContext,
    /// The account or membership has been deactivated.
    Inactive,
    /// The application is disabled or a required module is unavailable.
    Unavailable(Availability),
    /// None of the declared entry permissions are held.
    MissingEntry,
    /// The application-specific eligibility rule failed.
    Ineligible,
    /// The application did not declare this action.
    UnknownAction,
    /// Entry is permitted but the action permission is missing.
    MissingPermission,
}

impl<E> fmt::Display for AccessError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoPolicy => "no registered access policy",
            Self::Directory(_) => "membership lookup failed",
            Self::NoMembership => "no membership in this organization",
            Self::MismatchedContext => "membership context mismatch",
            Self::Inactive => "inactive identity or membership",
            Self::Unavailable(_) => "application or module unavailable",
            Self::MissingEntry => "entry permission required",
            Self::Ineligible => "application eligibility failed",
            Self::UnknownAction => "unregistered action",
            Self::MissingPermission => "action permission required",
        })
    }
}

impl<E: std::error::Error + 'static> std::error::Error for AccessError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Directory(e) => Some(e),
            _ => None,
        }
    }
}

/// Immutable policies bound to one installation. This holds no identities or grants.
#[derive(Debug)]
pub struct Access {
    platform: Platform,
    policies: BTreeMap<String, policy::Registered>,
}

impl Access {
    /// Validate all policies against the installed modules and one another.
    /// Installed applications without an explicit policy deny access.
    pub fn new(
        platform: Platform,
        policies: impl IntoIterator<Item = Policy>,
    ) -> Result<Self, PolicyError> {
        let policies = policy::register(&platform, policies)?;
        Ok(Self { platform, policies })
    }

    /// The same installation used when validating the policies.
    pub fn platform(&self) -> &Platform {
        &self.platform
    }

    /// Check application entry only. Use [`Self::authorize`] for a protected operation.
    pub fn enter<D: Directory>(
        &self,
        directory: &D,
        user: &D::UserId,
        org: &D::OrganizationId,
        app: &str,
    ) -> Result<(), AccessError<D::Error>> {
        self.check(directory, user, org, app, None)
    }

    /// Check entry, action permission and any required module together, using one lookup.
    /// The host must also scope the records involved in the operation.
    pub fn authorize<D: Directory>(
        &self,
        directory: &D,
        user: &D::UserId,
        org: &D::OrganizationId,
        app: &str,
        action: impl Permission,
    ) -> Result<(), AccessError<D::Error>> {
        self.check(directory, user, org, app, Some(action.key()))
    }

    fn check<D: Directory>(
        &self,
        directory: &D,
        user: &D::UserId,
        org: &D::OrganizationId,
        app: &str,
        action: Option<&str>,
    ) -> Result<(), AccessError<D::Error>> {
        let policy = self.policies.get(app).ok_or(AccessError::NoPolicy)?;
        let current = directory
            .lookup(user, org, app)
            .map_err(AccessError::Directory)?
            .ok_or(AccessError::NoMembership)?;
        if &current.user != user || &current.organization != org || current.application != app {
            return Err(AccessError::MismatchedContext);
        }
        if !current.active {
            return Err(AccessError::Inactive);
        }
        if !self.platform.is_enabled(&current.configuration, app) {
            return Err(AccessError::Unavailable(Availability::ApplicationDisabled));
        }
        if !policy
            .entries
            .iter()
            .any(|key| current.grants.contains(key))
        {
            return Err(AccessError::MissingEntry);
        }
        if !current.eligible {
            return Err(AccessError::Ineligible);
        }
        let Some(key) = action else { return Ok(()) };
        let required = policy.actions.get(key).ok_or(AccessError::UnknownAction)?;
        if !current.grants.contains(key) {
            return Err(AccessError::MissingPermission);
        }
        if let Some(module) = required {
            let status = self
                .platform
                .availability(&current.configuration, app, module);
            if status != Availability::Enabled {
                return Err(AccessError::Unavailable(status));
            }
        }
        Ok(())
    }
}
