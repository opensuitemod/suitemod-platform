# Equipment lending

A branch lends a camera to a borrower. The clerk can extend the loan only if the renewals package feature is compiled, the branch enables it and the clerk has the grant. A second branch and a clerk who loses their role must both be refused.

## Run in memory

Run from this directory with rustup and a linker. The example uses two Rust libraries from this source checkout. It has its own Cargo workspace and lockfile. It needs no web framework, UI checkout, database or Quality installation.

```sh
cargo run --locked
cargo run --locked --features renewals
cargo test --locked --all-features
```

The first run checks out the camera without installing renewals. In the second run, the extension starts disabled. The program turns it on, grants one extension and verifies that a repeat is rejected. The process exits unsuccessfully if a decision changes.

## Follow a loan

1. [The application](src/lib.rs) declares the module requirements, permission keys and standard role together. Removing the Cargo feature removes its permission and module from registration.
2. [The host](src/main.rs) builds a catalog, activates lending for a single branch and assigns the role explicitly. Installing a definition does not grant access.
3. The equipment record supplies the organization for each operation. The access layer reads the current membership each time. A production host must derive the actor from the session, load the record from trusted storage and coordinate the decision with the write.

To try a separate checkout, copy this directory without `target` and adjust the two dependency paths in [Cargo.toml](Cargo.toml) to point to the Platform crates. The [Quality configuration](suitemod-quality.toml) works unchanged. Run the Quality launcher from here with `full --config suitemod-quality.toml`.

## Run the same workflow in a browser

Follow the [Administration setup](../administration/README.md#try-equipment-lending) and run `../administration/run.sh --lending` from this directory. Check out an available item to a member, renew it, then record the return. The web host stores loans in PostgreSQL and sends an in-app notification for each change. Stopping the demo discards its database.

The [registration guide](../../docs/registration.md) traces the session, organization checks, storage, navigation and guidance. A clean host built with `--features lending` starts with the application disabled and no clerk assignments. Use `../administration/run.sh --test-lending` for both the clean installation and the populated browser workflow.
