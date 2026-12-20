# Integrate Suitemod Platform in a Rust host

The [core crate](../crates/platform-core/src/lib.rs) is a library. The [directory demo](../examples/directory/src/main.rs) and [CSV extension](../examples/export/src/lib.rs) are independent consumers. A project that needs only the module dependency rules can use `ModuleCatalog` directly.

For application entry and permission checks, see [the optional access crate](access.md).

For an application with an Administration listing, see [Register an independent Rust application](registration.md).

## Install from source

Place this checkout beside your Rust host and add this entry under the host's Cargo dependencies. Adjust the path if your directories differ.

```toml
[dependencies]
suitemod-platform-core = { path = "../suitemod-platform/crates/platform-core" }
```

## Build an application

The following program registers a reporting module and contributes an optional export from a separate definition. A host can choose contributions at compile time, as shown in the [demo manifest](../examples/directory/Cargo.toml). Changes to the included native code require rebuilding the host.

```rust
use suitemod_platform_core::{
    Application, Availability, Configuration, Extension, Module, Platform, PlatformError,
};

fn main() -> Result<(), PlatformError> {
    let staff = Application::new("staff")
        .with_module(Module::new("directory").enabled_by_default())
        .with_module(Module::new("reports").requires("directory"));
    let csv = Extension::new("staff", Module::new("export").requires("reports"));
    let host = Platform::new([staff], [csv])?;

    let mut settings = Configuration::default();
    host.set_application(&mut settings, "staff", true)?;
    host.update_modules(&mut settings, "staff", [
        ("reports".into(), true),
        ("export".into(), true),
    ].into())?;

    assert_eq!(host.availability(&settings, "staff", "export"), Availability::Enabled);
    host.set_application(&mut settings, "staff", false)?;
    assert_eq!(host.availability(&settings, "staff", "export"), Availability::ApplicationDisabled);
    assert!(settings.modules["staff"]["export"]);
    Ok(())
}
```

Build the immutable `Platform` once from trusted definitions. Each organization gets a distinct `Configuration`. Application and module identifiers start with a lowercase ASCII letter, followed by lowercase letters, digits, hyphens or underscores, up to 64 bytes total. Keep stored IDs stable across display name changes.

Applications start disabled unless declared `required()`. A required application stays enabled even if storage has a stale false flag. Modules default to off unless declared `enabled_by_default()`. Module identifiers are local to an application. Two applications may define their own `reports` module.

## Read a decision

Use `Platform::availability` for a host operation. The application gate is evaluated before the module.

| Result | Meaning |
| --- | --- |
| `UnknownApplication` | The host omitted that application. A saved activation flag cannot install it. |
| `ApplicationDisabled` | The organization has not activated it or has suspended it. |
| `NotInstalled` | The active application has no definition for this module. |
| `Disabled` | A saved flag or the default turns this module off. |
| `BlockedBy(id)` | A direct dependency is unavailable. Inspect that dependency to trace the cause. |
| `Enabled` | The feature is available. Check the actor's permissions and record scope before acting. |

For a settings screen, `ModuleCatalog::resolve` returns configured choices and effective values. If Directory is off while saved Reports and Export are on, the latter choices survive and both effective values become false. Restoring Directory makes both available again. These module views exclude application activation and omit keys from temporarily absent packages.

## Save changes safely

1. The host loads the latest organization record under a lock or version check and verifies the editor's current authority.
2. Apply `set_application` or `update_modules` to a working copy. A module edit merges all submitted changes before validation. Disable active dependents and their prerequisite together. Invalid edits leave the input configuration unchanged.
3. Persist the full configuration and any audit record in the same transaction. Do not replace raw choices with either resolved view. That would drop absent keys and could convert defaults into explicit overrides.
4. Check authorization again when executing a protected action, including in workers. The CLI resolves fictional memberships in memory. The [Administration host](../applications/administration/README.md) uses sessions, organization-scoped queries, row locks and transactional history for export settings.

## Compatibility and verification

The [portable cases](../crates/platform-core/tests/fixtures/module-catalog.json) come from the PHP implementation. The original adapter field records their source. The [Rust adapter](../crates/platform-core/tests/contract.rs) consumes the same inputs and expected results, rejecting non-Boolean values when reading JSON. This verifies module behavior only. The Rust [access rules](access.md) have their own tests. They do not implement the full PHP administration or panel APIs.

Run [the workspace checks](../README.md#verify-a-change) after changes. To browse the generated API locally, run `cargo doc --locked -p suitemod-platform-core --no-deps --open`.


## Measure availability checks

Run `cargo bench --locked -p suitemod-platform-core --bench availability` on an idle machine. The [benchmark](../crates/platform-core/benches/availability.rs) measures the last feature in enabled chains of different lengths. It reports the median and range of seven batch averages. Compare builds on the same machine. The measurement excludes startup, actor authorization, database calls, networking and CSV generation.
