use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use suitemod_platform_core::Configuration;

/// Current assignments for a single membership. Role names carry no implicit privileges.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grants {
    /// Stable permission strings assigned directly to the user.
    pub direct: BTreeSet<String>,
    /// Each assigned role and its current permission strings.
    pub roles: BTreeMap<String, BTreeSet<String>>,
}

impl Grants {
    pub(crate) fn contains(&self, id: &str) -> bool {
        self.direct.contains(id) || self.roles.values().any(|grants| grants.contains(id))
    }
}

/// One consistent observation of identity, organization and application state.
/// The host decides eligibility, for example whether a staff appointment is current.
pub struct Membership<'a, U, O> {
    /// Persistent identity ID from the trusted source.
    pub user: U,
    /// Organization owning both the settings and the assignments.
    pub organization: O,
    /// Application for which eligibility was evaluated.
    pub application: String,
    /// Whether the account and its membership are active.
    pub active: bool,
    /// Whether additional application entry rules pass.
    pub eligible: bool,
    /// Current settings for this organization.
    pub configuration: Cow<'a, Configuration>,
    /// Current direct and inherited grants for this membership.
    pub grants: Grants,
}

/// A host-owned source of trusted membership data. Each decision calls it at most once.
///
/// Resolve the authenticated identity separately. Read current state for the requested
/// organization and application together. Return `Ok(None)` for missing membership,
/// and propagate lookup failures rather than returning stale grants.
pub trait Directory {
    /// Stable identity type used by the host.
    type UserId: Eq;
    /// Stable organization type used by the host.
    type OrganizationId: Eq;
    /// Lookup failure, distinct from missing membership.
    type Error;

    /// Load a fresh snapshot for one decision.
    fn lookup(
        &self,
        user: &Self::UserId,
        organization: &Self::OrganizationId,
        application: &str,
    ) -> Lookup<'_, Self::UserId, Self::OrganizationId, Self::Error>;
}

/// A successful lookup may have no matching membership.
pub type Lookup<'a, U, O, E> = Result<Option<Membership<'a, U, O>>, E>;
