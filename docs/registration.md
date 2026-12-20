# Register an independent Rust application

Use [Equipment lending](../applications/lending/README.md) as a working example when a package needs both an access policy and an Administration listing. If you only need a module graph, use the [core](index.md). For multiple entry options or more complex policy rules, use the [access API](access.md) directly.

## Choose the owner

| Concern | Owner |
| --- | --- |
| Stable application ID, modules, prerequisites, permission keys and role templates | [The package](../applications/lending/src/lib.rs) |
| Which packages are installed in the build | [Host dependencies](../applications/administration/Cargo.toml) and [host registration](../applications/administration/src/applications.rs) |
| Graph checks, permission ownership and runtime policy | [Catalog](../crates/platform-access/src/catalog.rs) |
| Activation settings, user assignment, protected accounts and role synchronization | [Administration](../applications/administration/README.md) |
| Resource ownership, transactions and enforcement on each operation | The application serving the request |

## Connect a package

1. Export a function returning `suitemod_platform_access::catalog::Registration`. Give each operation one stable permission key. List module-dependent actions in `requirements`. Include the entry key in grantable permissions when roles should allow entry.
2. Declare an optional Cargo dependency in the consuming host and choose the feature that installs it. Add the package's registration to the host's `registrations()` list. Keep business definitions in the package. Leave the synchronization algorithm and protected administrator grants unchanged.
3. Construct `Catalog::new` once at startup. Registration rejects duplicate IDs, invalid module graphs, conflicting permissions, unknown action requirements, duplicate role names and grants from another application. Role names must be unique across this installation. Registration errors stop startup before seeding.
4. For a new installation, review initial activation and module defaults. Existing installations keep saved choices. A newly added optional application or module waits for activation. Removing an application from a build preserves its stored settings. Review standard role changes under **Applications → Administration** before applying them.
5. Use `catalog.access().authorize(...)` at the operation boundary with a fresh [Directory](access.md) snapshot. A role name alone grants nothing. Scope records to the selected organization. Recheck access after revocation, a branch switch and a module change.

## Trace a checkout

The [web demo](../applications/administration/README.md#try-equipment-lending) illustrates the pieces a second application can reuse.

1. The host includes the [optional migration](../applications/administration/database/lending/0001_01_01_000009_equipment.rs) only in builds with `lending`. It adds asset tags unique per organization and a unique index for one open loan per asset. Disabling the application preserves these records.
2. The [directory adapter](../applications/administration/src/administration/registered.rs) loads effective direct, global and local grants for active, eligible memberships. The host reads application settings under a shared lock. Administrative changes take the exclusive lock. The [account boundary](../applications/administration/src/administration/authority.rs) allows members to manage their own account while directory management still requires administrative authority.
3. The [register](../applications/administration/src/lending.rs) requires entry and **view equipment**. The application switcher and [guide feed](../applications/administration/src/panel.rs) use the same decision. Borrower options are available only to clerks with checkout permission. An entry-only member can see personal loans under **My profile**.
4. The [command handler](../applications/administration/src/lending/commands.rs) derives the actor from the session, checks the organization and locks the asset before reading its current loan. A stale revision returns 409. The [domain type](../applications/lending/src/lib.rs) checks the requested action and loan state. A new checkout requires an active, eligible borrower in that organization.
5. The loan, asset revision, history and borrower notification commit together. A loan is due seven calendar days after checkout using UTC. A renewal adds seven days to the original due date. Returning closes the loan and keeps its history. The inbox stores a category and links to a fresh personal view.

The [React screen](../applications/administration/resources/admin/lending.tsx) uses the shared Admin table and client-side filtering. It loads a whole organization’s register and eligible borrower choices. For a large inventory, implement server-side paging and member search before deployment.

## Verify both installations

From the Platform root, run the following commands in sequence. They share a build directory. Each installation creates a separate disposable database.

```sh
./verify.sh
./applications/administration/run.sh --test-install
./applications/administration/run.sh --test-lending
```

The first installation contains only Administration. The lending check first enables the Cargo feature `lending` without demo fixtures. Check that the package is registered, starts inactive, contributes only its own grants and assigns nobody. The [database check](../applications/administration/lending_check.py) verifies this on a fresh bootstrap. The same command then builds a separate fixture host and runs [transaction checks](../applications/administration/lending_demo_check.py) and [Chromium journeys](../applications/administration/tests/lending.spec.ts).

## Integration boundary

The catalog is a compile-time integration for trusted packages. It describes a single direct prerequisite per displayed feature and one entry permission per application. The core supports more complex graphs. Administration stores installation-wide choices and manages organization-scoped roles. A consuming service still has to load its own organization settings and grants. The CLI's example branch does not share a database with Administration.

The host explicitly wires routes, migrations, navigation, help catalogs and delivery. Registering metadata never executes plugin code from a manifest or exposes a business route. When adding a real application, test a complete authorized write and a rejected write through its actual host before moving another concern into the shared contract.
