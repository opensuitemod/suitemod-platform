# Suitemod Platform

[![Latest GitHub release](https://img.shields.io/github/v/release/opensuitemod/suitemod-platform?logo=github&color=2757cc)](https://github.com/opensuitemod/suitemod-platform/releases/latest)
[![GitHub Actions on main](https://github.com/opensuitemod/suitemod-platform/actions/workflows/verify.yml/badge.svg?branch=main)](https://github.com/opensuitemod/suitemod-platform/actions/workflows/verify.yml)
[![platform crates line coverage](https://raw.githubusercontent.com/opensuitemod/suitemod-platform/coverage/platform-crates.svg)](https://github.com/opensuitemod/suitemod-platform/tree/coverage)
[![Rust edition 2024](https://img.shields.io/badge/Rust-2024-9a4522?logo=rust)](https://github.com/opensuitemod/suitemod-platform/blob/main/Cargo.toml)
[![MIT license](https://img.shields.io/github/license/opensuitemod/suitemod-platform?color=53657d)](https://github.com/opensuitemod/suitemod-platform/blob/main/LICENSE)

Build modular Rust applications that share identity and permissions. Choose which modules ship with the host, let each organization enable its own features, and explain why a user can or cannot perform an action.

[Run the Rust example](#run-the-demo) · [Try Administration](#try-the-web-application) · [Integration guide](docs/index.md) · [Register a module](docs/registration.md) · [Account setup](applications/administration/ACCOUNTS.md)

**Two ways to use Platform**

- **Embed the crates.** The in-memory core uses only the Rust standard library. The optional [access crate](docs/access.md) checks application entry and permissions. Your host supplies authentication, membership, record scope and storage.
- **Run the application.** [Platform Administration](applications/administration/README.md) combines Laravel Rust, PostgreSQL and [Suitemod UI](https://github.com/opensuitemod/suitemod-ui) to manage accounts, roles and modules across organizations.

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

## Why can the same person export in only one organization?

In this fictional directory, an administrator reviews access for Avery Morgan, an operations lead. Avery can open the staff directory in both organizations. Harbor Works allows CSV exports. Summit Studios has disabled the export module, so the role alone cannot grant access.

![The access review compares Avery’s role, direct permissions and export availability in Harbor Works and Summit Studios](applications/administration/docs/organization-access.png)

[Follow the access review](applications/administration/README.md#review-access-across-organizations) · [See how decisions are evaluated](docs/index.md#read-a-decision)

## Try the web application

The [Administration application](applications/administration/README.md) runs on Laravel Rust. Manage users, review where permissions come from, toggle modules and preview appearance changes against a disposable PostgreSQL database. Open a [personal notification](applications/administration/README.md#review-a-notification) to review your assignments or use [Troubleshooting](applications/administration/ACCOUNTS.md#troubleshooting) to investigate missing invitations. Switch to the [Staff directory](applications/administration/docs/staff.png) to compare directory and export access across two organizations.

Install rustup, a linker, Python 3.10+, Docker and Node 24 with npm. Clone the matching [Suitemod UI](https://github.com/opensuitemod/suitemod-ui/tree/v0.1.0) release beside Platform. From a new directory, run the following commands. Skip either clone if that checkout already exists.

```sh
git clone --depth 1 --branch v0.1.0 https://github.com/opensuitemod/suitemod-platform.git
git clone --depth 1 --branch v0.1.0 https://github.com/opensuitemod/suitemod-ui.git
cd suitemod-platform
./applications/administration/run.sh
```

For an independent Staff directory with two organizations, run `./applications/administration/run.sh --staff`. Staff needs only Rust, Python and Docker.

## Bring your own application

The [Equipment lending example](applications/lending/README.md) uses one Rust crate for checkout, renewal and return. Run it in memory or [open the web demo](applications/administration/README.md#try-equipment-lending) to follow a checkout from a clerk’s register to a borrower’s inbox. The [registration guide](docs/registration.md) explains what belongs to an application and what a host must connect.

```sh
cargo run --locked --manifest-path applications/lending/Cargo.toml --features renewals
./applications/administration/run.sh --lending
```

## Run the demo

Use [rustup](https://rustup.rs/) and a system linker. Skip the first two commands if you already have a checkout. Run the same fictional staff directory with and without the optional export package. Rustup reads the pinned toolchain from [rust-toolchain.toml](rust-toolchain.toml).

```sh
git clone --branch v0.1.0 --depth 1 https://github.com/opensuitemod/suitemod-platform.git
cd suitemod-platform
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

Version 0.1.0 is the first Rust release. APIs may change before 1.0. Existing PHP installations have no automatic upgrade path.

## Verify a change

```sh
./verify.sh
```

This checks formatting, Clippy, tests and the demo's dependency tree in both configurations. It also builds the API documentation and verifies the runtime dependencies. The core has none. The access crate depends only on the core. The first run downloads development dependencies for the JSON specification tests.

For web changes, also run `./applications/administration/run.sh --test` to exercise the separate Laravel workspace and PostgreSQL integration.

For a focused check run `cargo test --locked -p suitemod-platform-core`. Open the [integration guide](docs/index.md) to connect your own application.

For Administration, follow the [application guide](applications/administration/README.md#verification) for Staff, a clean installation, an independent registration and the populated browser demo. The optional local Suitemod Quality checkout runs those workflows plus the portable core and launcher checks with `./check full --target platform`.

For a self-contained Linux x86_64 preview, [package and test Administration](applications/administration/README.md#package-a-local-preview) with `./applications/administration/run.sh --test-bundle`. The extracted archive uses Python and local Docker Compose. It requires no build tools or neighboring repositories to start.

## Line coverage

The badge covers Rust source in `crates/platform-core` and `crates/platform-access`. The examples, Equipment lending and the Administration host are outside this measurement. [See line counts and the measured commit](https://github.com/opensuitemod/suitemod-platform/tree/coverage). To reproduce the measurement from the repository root, run

```sh
rustup component add llvm-tools-preview
cargo install cargo-llvm-cov --version 0.9.4 --locked
cargo llvm-cov --locked --workspace --all-features
```

## Contribute

[Report a bug or request a feature](https://github.com/opensuitemod/suitemod-platform/issues/new/choose) · [Contribution guide](https://github.com/opensuitemod/.github/blob/main/CONTRIBUTING.md) · [Report a security issue privately](https://github.com/opensuitemod/.github/blob/main/SECURITY.md)
