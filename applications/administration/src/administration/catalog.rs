//! Management views of the immutable, trusted installation.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;
use suitemod_platform_access::catalog::{Catalog, Registration, StandardRole};
use suitemod_platform_core::{Configuration, States};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    enabled: bool,
    modules: States,
}
pub type Settings = BTreeMap<String, Choice>;

pub const ADMIN_PERMISSIONS: &[&str] = &[
    "list users",
    "create users",
    "update users",
    "delete users",
    "list roles",
    "create roles",
    "update roles",
    "delete roles",
    "manage host applications",
    "manage platform appearance",
    "manage role grants",
];

fn administration() -> Registration {
    Registration {
        id: "administration",
        entry: "enter administration",
        label: "Administration",
        permissions: ADMIN_PERMISSIONS,
        requirements: &[],
        modules: vec![],
        roles: &[StandardRole {
            name: "Platform Administrator",
            permissions: ADMIN_PERMISSIONS,
        }],
        required: true,
        enabled: true,
    }
}

static INSTALLATION: LazyLock<Catalog> = LazyLock::new(|| {
    Catalog::new(std::iter::once(administration()).chain(crate::applications::registrations()))
        .expect("invalid Administration catalog")
});

#[cfg(feature = "lending")]
pub fn access() -> &'static suitemod_platform_access::Access {
    INSTALLATION.access()
}

#[cfg(feature = "lending")]
pub fn configuration(stored: &Value) -> Configuration {
    let mut state = Configuration::default();
    for (id, choice) in installed(stored) {
        state.applications.insert(id.clone(), choice.enabled);
        state.modules.insert(id, choice.modules);
    }
    state
}

pub fn initialize() {
    LazyLock::force(&INSTALLATION);
}

pub fn catalog() -> &'static [Registration] {
    INSTALLATION.applications()
}

pub fn effective_modules(id: &str, stored: &Value) -> States {
    let choices = stored
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, value)| (key.clone(), value == true))
        .collect();
    INSTALLATION
        .access()
        .platform()
        .modules(id)
        .expect("installed application")
        .resolve(&choices)
        .effective
}

pub fn presentation() -> Value {
    Value::Array(catalog().iter().map(|app| {
        let modules: Vec<_> = app.modules.iter().map(|m| json!({
            "id":m.id,"label":m.label,"description":m.description,"requires":m.requires
        })).collect();
        json!({"id":app.id, "entry":app.entry, "label":app.label, "permissions":app.permissions,
            "requirements":app.requirements, "required": app.required, "modules":modules})
    }).collect())
}

pub fn defaults() -> Settings {
    catalog()
        .iter()
        .map(|a| {
            (
                a.id.to_string(),
                Choice {
                    enabled: a.required || a.enabled,
                    modules: a.modules.iter().map(|m| (m.id.into(), m.enabled)).collect(),
                },
            )
        })
        .collect()
}

pub fn validate(settings: &Settings) -> laravel::Result<()> {
    let apps = catalog();
    let platform = INSTALLATION.access().platform();
    if apps.len() != settings.len() {
        return Err(laravel::abort(422));
    }
    let mut state = Configuration::default();
    for app in apps {
        let choice = settings.get(app.id).ok_or_else(|| laravel::abort(422))?;
        if choice.modules.len() != app.modules.len()
            || app
                .modules
                .iter()
                .any(|m| !choice.modules.contains_key(m.id))
        {
            return Err(laravel::abort(422));
        }
        platform
            .set_application(&mut state, app.id, choice.enabled)
            .map_err(|_| laravel::abort(422))?;
        platform
            .update_modules(&mut state, app.id, choice.modules.clone())
            .map_err(|_| laravel::abort(422))?;
    }
    Ok(())
}

/// Show installed keys only. A newly installed optional feature waits for
/// explicit activation. Saved choices for absent packages stay in storage.
pub fn installed(stored: &serde_json::Value) -> Settings {
    catalog()
        .iter()
        .map(|app| {
            let previous = &stored[app.id];
            let choice = Choice {
                enabled: app.required || previous["enabled"] == true,
                modules: app
                    .modules
                    .iter()
                    .map(|module| {
                        (
                            module.id.to_string(),
                            previous["modules"][module.id] == true,
                        )
                    })
                    .collect(),
            };
            (app.id.to_owned(), choice)
        })
        .collect()
}

pub fn merge(mut stored: Settings, changes: Settings) -> Settings {
    for (id, choice) in changes {
        if let Some(existing) = stored.get_mut(&id) {
            existing.enabled = choice.enabled;
            existing.modules.extend(choice.modules);
        } else {
            stored.insert(id, choice);
        }
    }
    stored
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn new_installation_has_valid_defaults() {
        validate(&defaults()).unwrap();
        assert!(defaults()["administration"].enabled);
        #[cfg(feature = "fixtures")]
        {
            assert!(defaults()["inventory"].enabled);
            assert!(!defaults()["inventory"].modules["lots"]);
            assert!(!defaults()["returns"].enabled);
        }
        #[cfg(feature = "lending")]
        {
            assert!(!defaults()["lending"].enabled);
            assert!(
                catalog()
                    .iter()
                    .any(|a| a.id == "lending"
                        && a.roles.iter().any(|r| r.name == "Equipment clerk"))
            );
        }
    }

    #[test]
    fn editing_installed_modules_preserves_absent_packages_and_extensions() {
        let saved = json!({
            "administration":{"enabled":true,"modules":{"extension":true}},
            "offline":{"enabled":false,"modules":{"a":true}}
        });
        let visible = installed(&saved);
        assert!(!visible.contains_key("offline"));
        assert!(!visible["administration"].modules.contains_key("extension"));
        assert!(
            visible
                .iter()
                .all(|(id, state)| id == "administration" || !state.enabled)
        );
        let merged = merge(serde_json::from_value(saved).unwrap(), visible);
        assert!(merged["administration"].modules["extension"]);
        assert!(!merged["offline"].enabled);
        assert!(merged["offline"].modules["a"]);
    }
}
