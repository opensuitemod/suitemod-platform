//! Suitemod Platform composes trusted applications and optional modules.
//!
//! Build a [`Platform`] once. Load a separate [`Configuration`] for each organization.
//! Availability describes the installation. The host still owns authorization.
//!
//! ```
//! use suitemod_platform_core::{Application, Availability, Configuration, Module, Platform};
//!
//! let staff = Application::new("staff")
//!     .with_module(Module::new("directory").enabled_by_default())
//!     .with_module(Module::new("reports").requires("directory"));
//! let platform = Platform::new([staff], [])?;
//! let mut settings = Configuration::default();
//! platform.set_application(&mut settings, "staff", true)?;
//! platform.update_modules(&mut settings, "staff", [("reports".into(), true)].into())?;
//! assert_eq!(platform.availability(&settings, "staff", "reports"), Availability::Enabled);
//! # Ok::<(), suitemod_platform_core::PlatformError>(())
//! ```

#![deny(missing_docs)]

mod applications;
mod modules;

pub use applications::{
    Application, Availability, Configuration, Extension, Platform, PlatformError,
};
pub use modules::{Module, ModuleCatalog, ModuleError, Resolution, States};

fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}
