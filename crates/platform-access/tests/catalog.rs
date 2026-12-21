use suitemod_platform_access::{PolicyError, catalog::*};
use suitemod_platform_core::PlatformError;

fn application() -> Registration {
    Registration {
        id: "workshop",
        label: "Workshop",
        entry: "enter workshop",
        permissions: &["enter workshop", "book a slot"],
        requirements: &[("book a slot", "slots")],
        modules: vec![Feature {
            id: "slots",
            label: "Slots",
            description: "Book a time.",
            requires: None,
            enabled: false,
        }],
        roles: &[StandardRole {
            name: "Instructor",
            permissions: &["book a slot"],
        }],
        enabled: false,
        required: false,
    }
}

#[test]
fn reject_foreign_grants_and_name_collisions_before_sync() {
    let mut other = application();
    other.id = "library";
    other.entry = "enter library";
    other.permissions = &["enter library"];
    other.requirements = &[];
    other.roles = &[StandardRole {
        name: "instructor",
        permissions: &["enter library"],
    }];
    assert_eq!(
        Catalog::new([application(), other]).unwrap_err(),
        CatalogError::Role("instructor")
    );
    let mut app = application();
    app.roles = &[StandardRole {
        name: "Instructor",
        permissions: &["approve invoices"],
    }];
    assert!(matches!(
        Catalog::new([app]),
        Err(CatalogError::Grant("Instructor", "approve invoices"))
    ));
}

#[test]
fn malformed_module_rules_do_not_become_unrestricted_actions() {
    let mut app = application();
    app.requirements = &[("book a slot", "missing")];
    assert!(matches!(
        Catalog::new([app]),
        Err(CatalogError::Policy(PolicyError::UnknownModule { .. }))
    ));
    let mut app = application();
    app.requirements = &[("book a slot", "slots"), ("book a slot", "slots")];
    assert!(matches!(
        Catalog::new([app]),
        Err(CatalogError::Requirement("book a slot"))
    ));
    let mut app = application();
    app.requirements = &[("wrong key", "slots")];
    assert!(matches!(
        Catalog::new([app]),
        Err(CatalogError::Requirement("wrong key"))
    ));
}

#[test]
fn reject_duplicate_apps_and_keys_even_if_they_have_the_same_policy() {
    assert!(matches!(
        Catalog::new([application(), application()]),
        Err(CatalogError::Platform(PlatformError::Duplicate(_)))
    ));
    let mut other = application();
    other.id = "another";
    assert!(matches!(
        Catalog::new([application(), other]),
        Err(CatalogError::Policy(PolicyError::DuplicatePermission(_)))
    ));
}

#[test]
fn required_app_keeps_its_dependency_rules_when_read_from_the_catalog() {
    use suitemod_platform_core::{Availability, Configuration};
    let mut app = application();
    app.required = true;
    app.permissions = &["book a slot", "view schedule"];
    app.modules[0].enabled = true;
    app.modules.push(Feature {
        id: "reminders",
        requires: Some("slots"),
        label: "Reminders",
        description: "Remind participants.",
        enabled: false,
    });
    let catalog = Catalog::new([app]).unwrap();
    let host = catalog.access().platform();
    let mut settings = Configuration::default();
    let app = &catalog.applications()[0];
    assert_eq!(
        host.availability(&settings, app.id, "slots"),
        Availability::Enabled
    );
    assert!(host.set_application(&mut settings, app.id, false).is_err());
    settings.modules.insert(
        app.id.into(),
        [("slots".into(), false), ("reminders".into(), true)].into(),
    );
    assert_eq!(
        host.availability(&settings, app.id, "reminders"),
        Availability::BlockedBy("slots".into())
    );
}

#[test]
fn registration_diagnostics_identify_the_offending_rule() {
    let mut app = application();
    app.permissions = &["book a slot", "book a slot"];
    let err = Catalog::new([app]).unwrap_err();
    assert!(matches!(
        err,
        CatalogError::Policy(PolicyError::DuplicatePermission(_))
    ));
    assert!(err.to_string().contains("book a slot"));
}
