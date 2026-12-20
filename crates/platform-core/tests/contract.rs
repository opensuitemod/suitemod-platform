//! Run the original, unedited Suitemod Platform PHP specification as data.
//! The fixture's adapter field identifies its original PHPUnit consumer.
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use suitemod_platform_core::{Module, ModuleCatalog, States};

#[derive(Deserialize)]
struct Definition {
    id: String,
    #[serde(default)]
    default: bool,
    #[serde(default)]
    requires: Vec<String>,
}

fn evaluate(input: &Value) -> Value {
    let definitions: Vec<Definition> = serde_json::from_value(input["modules"].clone()).unwrap();
    let catalog = ModuleCatalog::new(definitions.into_iter().map(|d| {
        let module = Module::new(d.id);
        let module = if d.default {
            module.enabled_by_default()
        } else {
            module
        };
        d.requires.into_iter().fold(module, Module::requires)
    }));
    if input["operation"] == "construct" {
        return json!({"accepted": catalog.is_ok()});
    }
    let catalog = catalog.unwrap();
    let saved = serde_json::from_value::<States>(input["saved"].clone());
    match input["operation"].as_str().unwrap() {
        "evaluate" => {
            let result = catalog.resolve(&saved.unwrap());
            let probe = result.effective.get(input["probe"].as_str().unwrap()) == Some(&true);
            json!({"saved": result.configured, "effective": result.effective, "probe": probe})
        }
        "validate" => {
            json!({"accepted": saved.is_ok_and(|values| catalog.validate(&values).is_ok())})
        }
        other => panic!("unsupported operation {other}"),
    }
}

#[test]
fn portable_module_catalog() {
    let spec: Value = serde_json::from_str(include_str!("fixtures/module-catalog.json")).unwrap();
    assert_eq!(spec["specification_version"], 1);
    assert_eq!(spec["rule"], "platform.module-catalog");
    let cases = spec["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
    let mut seen = BTreeSet::new();
    for case in cases {
        let id = case["id"].as_str().unwrap();
        assert!(
            !id.is_empty() && seen.insert(id),
            "invalid or repeated case {id}"
        );
        assert_eq!(evaluate(&case["input"]), case["expected"], "case {id}");
    }
}
