//! Composition root. Link trusted packages here, keeping their definitions in the owning crate.
use suitemod_platform_access::catalog::Registration;

#[cfg(feature = "fixtures")]
#[path = "administration/fixtures.rs"]
mod fixtures;

pub fn registrations() -> Vec<Registration> {
    #[cfg(feature = "fixtures")]
    let apps = fixtures::applications();
    #[cfg(not(feature = "fixtures"))]
    let apps = Vec::new();

    #[cfg(feature = "lending")]
    let apps = apps
        .into_iter()
        .chain([equipment_lending::registration()])
        .collect();
    apps
}
