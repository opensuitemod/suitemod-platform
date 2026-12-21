use suitemod_platform_core::{
    Application, Availability, Configuration, Extension, Module, ModuleCatalog, ModuleError,
    Platform, PlatformError, States,
};

fn staff() -> Application {
    Application::new("staff")
        .with_module(Module::new("reports").requires("directory"))
        .with_module(Module::new("directory").enabled_by_default())
}

fn export() -> Extension {
    Extension::new("staff", Module::new("export").requires("reports"))
}

fn choices<const N: usize>(values: [(&str, bool); N]) -> States {
    values
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

#[test]
fn identifiers_are_bounded_and_stable() {
    for id in [
        "",
        "9app",
        "-app",
        "app.name",
        "app\n",
        "Á",
        "App",
        &"a".repeat(65),
    ] {
        assert_eq!(
            Platform::new([Application::new(id)], []).unwrap_err(),
            PlatformError::InvalidId(id.into())
        );
        assert_eq!(
            ModuleCatalog::new([Module::new(id)]).unwrap_err(),
            ModuleError::InvalidId(id.into())
        );
    }
    for id in ["a", "m_a-z09", &"a".repeat(64)] {
        ModuleCatalog::new([Module::new(id)]).unwrap();
        Platform::new([Application::new(id)], []).unwrap();
    }
}

#[test]
fn applications_and_contributions_are_scoped() {
    assert_eq!(
        Platform::new([staff(), staff()], []).unwrap_err(),
        PlatformError::Duplicate("staff".into())
    );
    assert_eq!(
        Platform::new([], [export()]).unwrap_err(),
        PlatformError::Unknown("staff".into())
    );
    assert_eq!(
        Platform::new([staff()], [export(), export()]).unwrap_err(),
        PlatformError::Modules {
            application: "staff".into(),
            source: ModuleError::Duplicate("export".into())
        }
    );
    let other = Application::new("finance")
        .required()
        .with_module(Module::new("reports"));
    let host = Platform::new([staff(), other], [export()]).unwrap();
    assert_eq!(
        host.applications().collect::<Vec<_>>(),
        ["finance", "staff"]
    );
    assert_eq!(
        host.modules("finance").unwrap().ids().collect::<Vec<_>>(),
        ["reports"]
    );
    let mut settings = Configuration::default();
    host.update_modules(&mut settings, "staff", choices([("reports", true)]))
        .unwrap();
    assert_eq!(
        host.availability(&settings, "finance", "reports"),
        Availability::Disabled
    );
    assert_eq!(
        host.availability(&settings, "finance", "export"),
        Availability::NotInstalled
    );
}

#[test]
fn dependencies_must_be_local_even_if_another_app_has_the_same_id() {
    let other = Application::new("finance").with_module(Module::new("export").requires("reports"));
    assert_eq!(
        Platform::new([staff(), other], []).unwrap_err(),
        PlatformError::Modules {
            application: "finance".into(),
            source: ModuleError::MissingDependency {
                module: "export".into(),
                dependency: "reports".into()
            }
        }
    );
}

#[test]
fn diagnostics_identify_the_actual_cycle() {
    let error = ModuleCatalog::new([
        Module::new("a").requires("b"),
        Module::new("b").requires("c"),
        Module::new("c").requires("b"),
    ])
    .unwrap_err();
    assert_eq!(
        error,
        ModuleError::Cycle(vec!["b".into(), "c".into(), "b".into()])
    );
}

#[test]
fn registrations_and_stored_choices_are_independent() {
    let host = Platform::new([staff(), Application::new("admin").required()], [export()]).unwrap();
    let mut settings = Configuration {
        applications: choices([("admin", false), ("absent", true)]),
        ..Configuration::default()
    };
    assert!(!host.is_enabled(&settings, "absent"));
    assert!(host.is_enabled(&settings, "admin"));
    assert_eq!(
        host.availability(&settings, "absent", "reports"),
        Availability::UnknownApplication
    );
    let before = settings.clone();
    assert!(host.set_application(&mut settings, "admin", false).is_err());
    assert!(host.set_application(&mut settings, "absent", true).is_err());
    assert!(
        host.update_modules(&mut settings, "absent", States::new())
            .is_err()
    );
    assert_eq!(settings, before);
    let edits = choices([("reports", true), ("export", true)]);
    host.update_modules(&mut settings, "staff", edits.clone())
        .unwrap();
    assert_eq!(
        host.availability(&settings, "staff", "export"),
        Availability::ApplicationDisabled
    );
    for active in [true, false, true] {
        host.set_application(&mut settings, "staff", active)
            .unwrap();
        assert_eq!(
            host.availability(&settings, "staff", "export"),
            if active {
                Availability::Enabled
            } else {
                Availability::ApplicationDisabled
            }
        );
        assert_eq!(settings.modules["staff"], edits);
    }
}

#[test]
fn extension_absence_survives_unrelated_edits_and_reinstall() {
    let full = Platform::new([staff()], [export()]).unwrap();
    let base = Platform::new([staff()], []).unwrap();
    let mut settings = Configuration::default();
    full.set_application(&mut settings, "staff", true).unwrap();
    full.update_modules(
        &mut settings,
        "staff",
        choices([("reports", true), ("export", true)]),
    )
    .unwrap();
    assert_eq!(
        base.availability(&settings, "staff", "export"),
        Availability::NotInstalled
    );
    let before = settings.clone();
    assert!(
        base.update_modules(&mut settings, "staff", choices([("export", false)]))
            .is_err()
    );
    assert_eq!(settings, before);
    base.update_modules(&mut settings, "staff", choices([("reports", false)]))
        .unwrap();
    assert!(settings.modules["staff"]["export"]);
    assert_eq!(
        full.availability(&settings, "staff", "export"),
        Availability::BlockedBy("reports".into())
    );
    full.update_modules(&mut settings, "staff", choices([("reports", true)]))
        .unwrap();
    assert_eq!(
        full.availability(&settings, "staff", "export"),
        Availability::Enabled
    );
}

#[test]
fn partial_writes_validate_the_merged_state_and_never_partially_apply() {
    let host = Platform::new([staff()], [export()]).unwrap();
    let mut settings = Configuration::default();
    host.update_modules(&mut settings, "staff", choices([("reports", true)]))
        .unwrap();
    assert!(!settings.modules["staff"].contains_key("directory"));
    let before = settings.clone();
    assert!(
        host.update_modules(
            &mut settings,
            "staff",
            choices([("directory", false), ("export", true)])
        )
        .is_err()
    );
    assert_eq!(settings, before);
    host.update_modules(
        &mut settings,
        "staff",
        choices([("reports", false), ("directory", false)]),
    )
    .unwrap();
    assert!(!settings.modules["staff"]["directory"]);
}

#[test]
fn diamond_graph_obeys_every_prerequisite_in_any_registration_order() {
    let graph = [
        Module::new("a").requires("b").requires("c"),
        Module::new("b").requires("d"),
        Module::new("c").requires("d"),
        Module::new("d"),
    ];
    let one = ModuleCatalog::new(graph.clone()).unwrap();
    let two = ModuleCatalog::new(graph.into_iter().rev()).unwrap();
    for mask in 0..16 {
        let states = choices([
            ("a", mask & 1 != 0),
            ("b", mask & 2 != 0),
            ("c", mask & 4 != 0),
            ("d", mask & 8 != 0),
        ]);
        let result = one.resolve(&states);
        assert_eq!(result, two.resolve(&states));
        assert_eq!(result.effective["a"], mask == 15);
    }
}

#[test]
fn long_dependency_chains_are_evaluated_without_recursion() {
    let graph = (0..4096).map(|i| {
        let module = Module::new(format!("m{i}"));
        if i == 4095 {
            module
        } else {
            module.requires(format!("m{}", i + 1))
        }
    });
    let catalog = ModuleCatalog::new(graph).unwrap();
    let states = catalog
        .ids()
        .map(|id| (id.to_owned(), id != "m4095"))
        .collect();
    assert!(!catalog.resolve(&states).effective["m0"]);
}

#[test]
fn a_broken_extension_identifies_the_host_and_preserves_the_module_cause() {
    use std::error::Error;
    let orphan = Extension::new("staff", Module::new("payroll").requires("timesheets"));
    let error = Platform::new([staff()], [orphan]).unwrap_err();
    assert!(error.to_string().contains("staff"));
    let cause = error.source().unwrap();
    assert_eq!(
        cause.downcast_ref::<ModuleError>(),
        Some(&ModuleError::MissingDependency {
            module: "payroll".into(),
            dependency: "timesheets".into(),
        })
    );
    assert!(cause.to_string().contains("timesheets"));
    assert!(PlatformError::Unknown("staff".into()).source().is_none());
}
