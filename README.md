# Suitemod Platform

Compose Rust applications from independently developed modules. The host chooses which packages to include, each organization keeps its own settings, and Platform checks whether a feature and its prerequisites are available.

Version 0.1.0 is the first Rust release. Its APIs may change before 1.0. Existing PHP installations have no automatic upgrade path. The core runs in memory using the Rust standard library. The optional access crate checks application entry and action permissions. A host supplies authentication, membership data, record scope, storage and presentation. [Suitemod Platform Administration](applications/administration/README.md) provides a Rust and React host for managing shared accounts and access.

[Open the web demo](applications/administration/README.md) · [Configure account services](applications/administration/ACCOUNTS.md) · [Run the CLI](#run-the-demo) · [Integrate the core](docs/index.md) · [Check access](docs/access.md) · [Verify a change](#verify-a-change) · [MIT license](LICENSE)

## What you can do

| Capability | Example |
| --- | --- |
| [Register applications](crates/platform-core/src/applications.rs) | Keep an administration application required while allowing a host to suspend its staff directory. |
| [Extend an application](examples/export/src/lib.rs) | Supply CSV export from an optional package. The base application can still compile without it. |
| [Validate dependencies](crates/platform-core/src/modules.rs) | Reject missing modules, conflicting IDs, cycles and inconsistent defaults before serving requests. |
| [Keep settings across upgrades](crates/platform-core/tests/composition.rs) | Preserve a disabled organization's choices or a temporarily absent extension's settings. Reject invalid edits without partially applying them. |
| [Authorize a request](docs/access.md) | Check active membership, eligibility, direct grants and role grants for the current organization. |
| [Explain a decision](docs/index.md#read-a-decision) | Distinguish an absent module, inactive application, disabled feature and unavailable prerequisite. |
| [Manage shared access](applications/administration/README.md) | Invite a colleague, delegate management of one organization, and see which permissions come from roles or direct grants. |
| [Review changes](applications/administration/src/administration/history.rs) | Check who changed a membership, compare grants and trace an action back to the person affected. |

## Try the web application

The [Administration application](applications/administration/README.md) runs on Laravel Rust. Manage users, review where permissions come from, toggle modules and preview appearance changes against a disposable PostgreSQL database. Open a [personal notification](applications/administration/README.md#review-a-notification) to review your assignments or use [Troubleshooting](applications/administration/ACCOUNTS.md#troubleshooting) to investigate missing invitations. Switch to the [Staff directory](applications/administration/docs/staff.png) to compare directory and export access across two organizations.

Clone the matching [Suitemod UI](https://github.com/opensuitemod/suitemod-ui/tree/v0.1.0) release beside Platform. From the root of this checkout, run

```sh
git clone --depth 1 --branch v0.1.0 https://github.com/opensuitemod/suitemod-ui.git ../suitemod-ui
./applications/administration/run.sh
```

Use rustup, a linker, Python 3.10+, Docker, Node 24 and a neighboring `suitemod-ui` checkout with Admin and Guidance. For an independent Staff directory with two organizations, run `./applications/administration/run.sh --staff`. Staff needs only Rust, Python and Docker.

## Bring your own application

The [Equipment lending example](applications/lending/README.md) uses one Rust crate for checkout, renewal and return. Run it in memory or [open the web demo](applications/administration/README.md#try-equipment-lending) to follow a checkout from a clerk’s register to a borrower’s inbox. The [registration guide](docs/registration.md) explains what belongs to an application and what a host must connect.

```sh
cargo run --locked --manifest-path applications/lending/Cargo.toml --features renewals
./applications/administration/run.sh --lending
```

## Run the demo

Use a checkout with [rustup](https://rustup.rs/) and a system linker. From the repository root, run the same fictional staff directory with and without the optional export package. Rustup reads the pinned toolchain from [rust-toolchain.toml](rust-toolchain.toml).

```sh
cargo run --locked -p directory-demo
cargo run --locked -p directory-demo --features export
```

The first build reports that the export package is absent. In the second, Harbor has enabled export and Summit has left it off. The [host](examples/directory/src/main.rs) checks the user's organization and permissions before passing permitted records to the export package.

```text
Installed modules — directory, reports, export
Harbor manager — export allowed
Name,Team
"Amira Patel","Operations"
"Sam Ellis","Customer Care"

Harbor reader — permission denied
Summit manager — export disabled
Harbor manager requesting Summit — outside organization
Harbor during suspension — staff application disabled
```

After reactivation, Harbor exports the same two records. The demo then revokes the role’s export permission. The manager can still enter Staff, but the next export reports `permission denied`. The demo uses fictional rows, an in-memory directory and standard output. It needs no credentials, network service or database.

## Verify a change

```sh
./verify.sh
```

This checks formatting, Clippy, tests and the demo's dependency tree in both configurations. It also builds the API documentation and verifies the runtime dependencies. The core has none. The access crate depends only on the core. The first run downloads development dependencies for the JSON specification tests.

For web changes, also run `./applications/administration/run.sh --test` to exercise the separate Laravel workspace and PostgreSQL integration.

For a focused check run `cargo test --locked -p suitemod-platform-core`. Open the [integration guide](docs/index.md) to connect your own application.

For Administration, follow the [application guide](applications/administration/README.md#verification) for Staff, a clean installation, an independent registration and the populated browser demo. The optional local Suitemod Quality checkout runs those workflows plus the portable core and launcher checks with `./check full --target platform`.

For a self-contained Linux x86_64 preview, [package and test Administration](applications/administration/README.md#package-a-local-preview) with `./applications/administration/run.sh --test-bundle`. The extracted archive uses Python and local Docker Compose. It requires no build tools or neighboring repositories to start.
