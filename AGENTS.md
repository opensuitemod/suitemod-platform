# Suitemod Platform

Start with the [README](README.md) and the [integration guide](docs/index.md).
Keep the core independent of hosts, storage, web frameworks and the example
extensions. Preserve stable identifiers and saved settings when a package
is disabled or absent. Runtime availability and actor authorization are
separate decisions. For changes to actor checks, follow the [access guide](docs/access.md). Keep permission identifiers in the application that owns them, load fresh membership on every operation and test revocation across organization boundaries.

Run `./verify.sh` before submitting changes. Keep the portable specification
and its original case identifiers intact when changing the Rust adapter.
Add regression tests for changes to composition or configuration.
Publication, immutable releases and deployment require explicit approval.

The [Administration host](applications/administration/README.md) owns its web
routes, account workflows, migrations and guide catalog. Keep fixtures opt-in.
For host changes run its `./run.sh --test`, `./run.sh --test-install`, `./run.sh --test-lending` and
`./run.sh --test-admin`. Test with owned disposable databases. Keep account
mail, credentials and session identifiers out of documentation and logs.
Follow the [registration guide](docs/registration.md) when adding applications. Keep role and module metadata in the owning package.
For identity changes use the [account test boundaries](applications/administration/README.md#what-the-account-tests-cover).
Check the locked framework transport and login driver before adding dependencies.
Keep password reset separate from MFA replacement. A local message file or
synthetic gateway assertion only verifies the corresponding local behavior.

Keep the two-step password flow in the Administration host. Test the absence
of a signed-in session before MFA, one-time challenge expiry and revocation.
Use the [account configuration guide](applications/administration/ACCOUNTS.md)
for settings, worker and provider changes. Preserve issuer and subject bindings.
Use the local test issuer, file worker and virtual authenticator for automation.
