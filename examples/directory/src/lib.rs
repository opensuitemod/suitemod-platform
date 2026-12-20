//! Staff definitions shared by the command-line and web hosts.
use suitemod_platform_access::{Permission, Policy};
use suitemod_platform_core::{Application, Module, Platform, PlatformError};

pub fn staff_application() -> Application {
    Application::new("staff")
        .with_module(Module::new("directory").enabled_by_default())
        .with_module(Module::new("reports").requires("directory"))
}

pub fn installation() -> Result<Platform, PlatformError> {
    #[cfg(feature = "export")]
    let extensions = [directory_export::registration()];
    #[cfg(not(feature = "export"))]
    let extensions = [];
    Platform::new([staff_application()], extensions)
}

#[derive(Clone, Copy)]
pub enum StaffPermission {
    Enter,
    Export,
}

impl Permission for StaffPermission {
    fn key(self) -> &'static str {
        match self {
            Self::Enter => "enter staff",
            Self::Export => "export staff",
        }
    }
}

pub fn staff_policy() -> Policy {
    let policy = Policy::new("staff", StaffPermission::Enter);
    #[cfg(feature = "export")]
    let policy = policy.module_action(StaffPermission::Export, "export");
    policy
}
