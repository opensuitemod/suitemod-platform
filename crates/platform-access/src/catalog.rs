//! Optional application metadata shared by a management interface and the
//! runtime authorization layer. Only trusted Rust packages supply definitions.
use crate::{Access, Permission, Policy, PolicyError};
use std::{collections::BTreeSet, fmt};
use suitemod_platform_core::{Application, Module, Platform, PlatformError};

/// A configurable feature displayed by an administration host.
#[derive(Clone, Copy, Debug)]
pub struct Feature {
    /// Stable module identifier within this application.
    pub id: &'static str,
    /// Display name.
    pub label: &'static str,
    /// Explain the effect of turning the module on.
    pub description: &'static str,
    /// Prerequisite in the same application.
    pub requires: Option<&'static str>,
    /// Initial choice for new installations.
    pub enabled: bool,
}

/// A named template for explicit host synchronization. Never assigns a user.
#[derive(Clone, Copy, Debug)]
pub struct StandardRole {
    /// Installation-wide unique role name.
    pub name: &'static str,
    /// Grants owned by the declaring application.
    pub permissions: &'static [&'static str],
}

/// One application's installable definition. The entry key may be omitted
/// from grantable permissions if entry is managed separately by the host.
#[derive(Debug)]
pub struct Registration {
    /// Stable application identifier.
    pub id: &'static str,
    /// Display name.
    pub label: &'static str,
    /// Entry permission, separate from any action.
    pub entry: &'static str,
    /// Keys that may be assigned by the host.
    pub permissions: &'static [&'static str],
    /// Pairs of action keys and required module identifiers.
    pub requirements: &'static [(&'static str, &'static str)],
    /// Modules in display order.
    pub modules: Vec<Feature>,
    /// Role templates owned by the application.
    pub roles: &'static [StandardRole],
    /// Prevent deactivation of a foundational application.
    pub required: bool,
    /// Activate on a new installation. Existing installations decide separately.
    pub enabled: bool,
}

/// Refuse invalid registrations before publishing any definitions.
#[derive(Debug, PartialEq, Eq)]
pub enum CatalogError {
    /// Application or module graph error.
    Platform(PlatformError),
    /// Conflicting or invalid access rule.
    Policy(PolicyError),
    /// Invalid or duplicate standard role name.
    Role(&'static str),
    /// A role grants an undeclared key or grants it twice.
    Grant(&'static str, &'static str),
    /// A module restriction is ambiguous or refers to an undeclared action.
    Requirement(&'static str),
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Platform(e) => e.fmt(f),
            Self::Policy(e) => e.fmt(f),
            Self::Role(name) => write!(f, "invalid or duplicate role {name:?}"),
            Self::Grant(role, key) => write!(f, "invalid or duplicate grant {key:?} for {role:?}"),
            Self::Requirement(key) => write!(f, "invalid or duplicate module rule for {key:?}"),
        }
    }
}
impl std::error::Error for CatalogError {}

/// Immutable, validated metadata and matching runtime policy for one host.
#[derive(Debug)]
pub struct Catalog {
    apps: Vec<Registration>,
    access: Access,
}

#[derive(Clone, Copy)]
struct Key(&'static str);
impl Permission for Key {
    fn key(self) -> &'static str {
        self.0
    }
}

impl Registration {
    fn application(&self) -> Application {
        let mut app = Application::new(self.id);
        if self.required {
            app = app.required();
        }
        for feature in &self.modules {
            let mut module = Module::new(feature.id);
            if feature.enabled {
                module = module.enabled_by_default();
            }
            if let Some(id) = feature.requires {
                module = module.requires(id);
            }
            app = app.with_module(module);
        }
        app
    }

    fn policy(&self) -> Result<Policy, CatalogError> {
        let mut policy = Policy::new(self.id, Key(self.entry));
        let mut rules = std::collections::BTreeMap::new();
        for &(key, module) in self.requirements {
            if key == self.entry
                || !self.permissions.contains(&key)
                || rules.insert(key, module).is_some()
            {
                return Err(CatalogError::Requirement(key));
            }
        }
        let mut seen = BTreeSet::new();
        for &key in self.permissions {
            if !seen.insert(key) {
                return Err(CatalogError::Policy(PolicyError::DuplicatePermission(key)));
            }
            if key != self.entry {
                policy = match rules.get(key) {
                    Some(&module) => policy.module_action(Key(key), module),
                    None => policy.action(Key(key)),
                };
            }
        }
        Ok(policy)
    }
}

impl Catalog {
    /// Validate the complete graph, role ownership and action rules together.
    pub fn new(apps: impl IntoIterator<Item = Registration>) -> Result<Self, CatalogError> {
        let apps: Vec<_> = apps.into_iter().collect();
        let platform = Platform::new(apps.iter().map(Registration::application), [])
            .map_err(CatalogError::Platform)?;
        let policies = apps
            .iter()
            .map(Registration::policy)
            .collect::<Result<Vec<_>, _>>()?;
        let access = Access::new(platform, policies).map_err(CatalogError::Policy)?;
        let mut names = BTreeSet::new();
        for app in &apps {
            for role in app.roles {
                let name = role.name;
                if name.is_empty()
                    || name.trim() != name
                    || name.chars().any(char::is_control)
                    || !names.insert(name.to_lowercase())
                {
                    return Err(CatalogError::Role(name));
                }
                let mut seen = BTreeSet::new();
                for &key in role.permissions {
                    if !app.permissions.contains(&key) || !seen.insert(key) {
                        return Err(CatalogError::Grant(name, key));
                    }
                }
            }
        }
        Ok(Self { apps, access })
    }

    /// Definitions in host display order.
    pub fn applications(&self) -> &[Registration] {
        &self.apps
    }

    /// Enforce the same action and module rules that the host displays.
    pub fn access(&self) -> &Access {
        &self.access
    }
}
