use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use suitemod_platform_core::Platform;

/// Implement on an application-owned enum. Keep the exact key stable across renames.
pub trait Permission: Copy {
    /// Permission identifier shared with the host's grant store.
    fn key(self) -> &'static str;
}

/// Declares one application's entry permissions and protected operations.
///
/// Each additional entry key is an alternative. An action always needs entry as well.
#[derive(Debug)]
#[must_use]
pub struct Policy {
    pub(crate) app: String,
    entries: Vec<&'static str>,
    actions: Vec<(&'static str, Option<String>)>,
}

impl Policy {
    /// Start a policy with a mandatory first entry identifier.
    pub fn new(app: impl Into<String>, entry: impl Permission) -> Self {
        Self {
            app: app.into(),
            entries: vec![entry.key()],
            actions: Vec::new(),
        }
    }

    /// Allow a second route to entry.
    pub fn or_entry(mut self, permission: impl Permission) -> Self {
        self.entries.push(permission.key());
        self
    }

    /// Declare an operation available independently of optional modules.
    pub fn action(mut self, permission: impl Permission) -> Self {
        self.actions.push((permission.key(), None));
        self
    }

    /// Declare an operation that always requires the specified installed module.
    pub fn module_action(mut self, permission: impl Permission, module: impl Into<String>) -> Self {
        self.actions.push((permission.key(), Some(module.into())));
        self
    }
}

/// Registration errors prevent a partially configured access layer from starting.
#[derive(Debug, PartialEq, Eq)]
pub enum PolicyError {
    /// The target application is absent.
    UnknownApplication(String),
    /// The host provided more than one policy for this application.
    DuplicateApplication(String),
    /// The key is empty, contains control characters or has surrounding whitespace.
    InvalidPermission(&'static str),
    /// A permission was declared twice, including across applications.
    DuplicatePermission(&'static str),
    /// The owning application did not install the module required by an action.
    UnknownModule {
        /// Application declaring the operation.
        application: String,
        /// Missing prerequisite module.
        module: String,
    },
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownApplication(app) => write!(f, "unknown application {app}"),
            Self::DuplicateApplication(app) => write!(f, "duplicate policy for {app}"),
            Self::InvalidPermission(key) => write!(f, "invalid permission {key:?}"),
            Self::DuplicatePermission(key) => write!(f, "duplicate permission {key:?}"),
            Self::UnknownModule {
                application,
                module,
            } => write!(f, "{application} does not provide module {module}"),
        }
    }
}

impl std::error::Error for PolicyError {}

#[derive(Debug)]
pub(crate) struct Registered {
    pub entries: Vec<&'static str>,
    pub actions: BTreeMap<&'static str, Option<String>>,
}

pub(crate) fn register(
    platform: &Platform,
    definitions: impl IntoIterator<Item = Policy>,
) -> Result<BTreeMap<String, Registered>, PolicyError> {
    let mut policies = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for Policy {
        app,
        entries,
        actions,
    } in definitions
    {
        if policies.contains_key(&app) {
            return Err(PolicyError::DuplicateApplication(app));
        }
        let catalog = platform
            .modules(&app)
            .ok_or_else(|| PolicyError::UnknownApplication(app.clone()))?;
        for &key in entries.iter().chain(actions.iter().map(|(key, _)| key)) {
            if key.is_empty() || key.trim() != key || key.chars().any(char::is_control) {
                return Err(PolicyError::InvalidPermission(key));
            }
            if !seen.insert(key) {
                return Err(PolicyError::DuplicatePermission(key));
            }
        }
        for module in actions.iter().filter_map(|(_, module)| module.as_ref()) {
            if !catalog.contains(module) {
                return Err(PolicyError::UnknownModule {
                    application: app,
                    module: module.clone(),
                });
            }
        }
        policies.insert(
            app,
            Registered {
                entries,
                actions: actions.into_iter().collect(),
            },
        );
    }
    Ok(policies)
}
