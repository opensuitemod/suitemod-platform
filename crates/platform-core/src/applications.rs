use std::collections::BTreeMap;
use std::fmt;

use crate::{Module, ModuleCatalog, ModuleError, States};

/// A trusted application definition assembled at startup.
#[derive(Debug, Clone)]
#[must_use]
pub struct Application {
    id: String,
    required: bool,
    modules: Vec<Module>,
}

impl Application {
    /// Create an application that starts disabled.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            required: false,
            modules: Vec::new(),
        }
    }

    /// Ensure a foundational application is always available when installed.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// Declare a module owned by this application.
    pub fn with_module(mut self, module: Module) -> Self {
        self.modules.push(module);
        self
    }
}

/// One optional contribution targeting a specific installed application.
#[derive(Debug, Clone)]
#[must_use]
pub struct Extension {
    target: String,
    module: Module,
}

impl Extension {
    /// Bind a contribution to its intended application.
    pub fn new(target: impl Into<String>, module: Module) -> Self {
        Self {
            target: target.into(),
            module,
        }
    }
}

/// One organization's raw choices. Store the entire value to preserve inactive settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Configuration {
    /// Application activation by ID.
    pub applications: States,
    /// Per-application module choices.
    pub modules: BTreeMap<String, States>,
}

/// The reason an installed feature can or cannot run, before any user policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Availability {
    /// No such application is installed.
    UnknownApplication,
    /// The host has not activated the application.
    ApplicationDisabled,
    /// This build did not register the requested module.
    NotInstalled,
    /// The module is off according to settings or defaults.
    Disabled,
    /// This direct prerequisite is unavailable.
    BlockedBy(String),
    /// All installation and configuration checks passed. The actor still needs authorization.
    Enabled,
}

/// Registration and configuration failures scoped to a host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformError {
    /// Invalid application identifier.
    InvalidId(String),
    /// A second registration used the same identifier.
    Duplicate(String),
    /// A contribution or edit targeted an absent application.
    Unknown(String),
    /// An edit tried to disable a required application.
    Required(String),
    /// A module graph or proposal failed validation.
    Modules {
        /// Application owning the graph.
        application: String,
        /// Underlying validation error.
        source: ModuleError,
    },
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(id) => write!(f, "invalid application identifier {id:?}"),
            Self::Duplicate(id) => write!(f, "duplicate application {id}"),
            Self::Unknown(id) => write!(f, "unknown application {id}"),
            Self::Required(id) => write!(f, "cannot disable required application {id}"),
            Self::Modules {
                application,
                source,
            } => write!(f, "application {application} has a module error — {source}"),
        }
    }
}

impl std::error::Error for PlatformError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Modules { source, .. } => Some(source),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
struct Installed {
    required: bool,
    catalog: ModuleCatalog,
}

/// Immutable registrations for one host. Configuration is supplied per request.
#[derive(Debug, Clone)]
pub struct Platform {
    installed: BTreeMap<String, Installed>,
}

impl Platform {
    /// Assemble all trusted contributions before validating each application's graph.
    pub fn new(
        applications: impl IntoIterator<Item = Application>,
        extensions: impl IntoIterator<Item = Extension>,
    ) -> Result<Self, PlatformError> {
        let mut definitions = BTreeMap::new();
        for app in applications {
            let id = app.id.clone();
            if !crate::valid_id(&id) {
                return Err(PlatformError::InvalidId(id));
            }
            if definitions.insert(id.clone(), app).is_some() {
                return Err(PlatformError::Duplicate(id));
            }
        }
        for extension in extensions {
            let target = definitions
                .get_mut(&extension.target)
                .ok_or(PlatformError::Unknown(extension.target))?;
            target.modules.push(extension.module);
        }
        let mut installed = BTreeMap::new();
        for (id, app) in definitions {
            let catalog =
                ModuleCatalog::new(app.modules).map_err(|source| PlatformError::Modules {
                    application: id.clone(),
                    source,
                })?;
            installed.insert(
                id,
                Installed {
                    required: app.required,
                    catalog,
                },
            );
        }
        Ok(Self { installed })
    }

    /// Discover installed application IDs in deterministic order.
    pub fn applications(&self) -> impl Iterator<Item = &str> {
        self.installed.keys().map(String::as_str)
    }

    /// Look up the module definitions for an application, even if disabled.
    pub fn modules(&self, app: &str) -> Option<&ModuleCatalog> {
        self.installed.get(app).map(|entry| &entry.catalog)
    }

    /// Missing applications are always unavailable.
    pub fn is_enabled(&self, config: &Configuration, app: &str) -> bool {
        self.installed
            .get(app)
            .is_some_and(|entry| entry.required || config.applications.get(app) == Some(&true))
    }

    /// Set application activation without deleting any module choices.
    pub fn set_application(
        &self,
        config: &mut Configuration,
        app: &str,
        enabled: bool,
    ) -> Result<(), PlatformError> {
        let entry = self
            .installed
            .get(app)
            .ok_or_else(|| PlatformError::Unknown(app.into()))?;
        if entry.required && !enabled {
            return Err(PlatformError::Required(app.into()));
        }
        config.applications.insert(app.into(), enabled);
        Ok(())
    }

    /// Apply a validated partial edit. A rejected edit leaves all configuration unchanged.
    pub fn update_modules(
        &self,
        config: &mut Configuration,
        app: &str,
        edits: States,
    ) -> Result<(), PlatformError> {
        let catalog = self
            .modules(app)
            .ok_or_else(|| PlatformError::Unknown(app.into()))?;
        let empty = States::new();
        let next = catalog
            .merge(config.modules.get(app).unwrap_or(&empty), edits)
            .map_err(|source| PlatformError::Modules {
                application: app.into(),
                source,
            })?;
        config.modules.insert(app.into(), next);
        Ok(())
    }

    /// Check application activation and the module graph. The host enforces user access separately.
    pub fn availability(&self, config: &Configuration, app: &str, module: &str) -> Availability {
        let Some(catalog) = self.modules(app) else {
            return Availability::UnknownApplication;
        };
        if !self.is_enabled(config, app) {
            return Availability::ApplicationDisabled;
        }
        catalog.availability(module, config.modules.get(app).unwrap_or(&States::new()))
    }
}
