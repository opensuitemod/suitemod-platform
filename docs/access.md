# Authorize an application action

A manager opens Staff, then loses permission to export while their session remains active. Opening Staff should still work. The next export must fail. Run the [directory demo](../examples/directory/src/main.rs) with `cargo run --locked -p directory-demo --features export` to see both decisions.

## Choose the boundary

Use the [core](index.md) on its own if your host already manages access. Add [suitemod-platform-access](../crates/platform-access/src/lib.rs) to share entry and action rules across applications. A host beside this checkout can use both crates from source.

```toml
[dependencies]
suitemod-platform-core = { path = "../suitemod-platform/crates/platform-core" }
suitemod-platform-access = { path = "../suitemod-platform/crates/platform-access" }
```

The example below uses numeric IDs and a single fictional member. Your host chooses the identity types and supplies the source of current assignments. The snapshot borrows the configuration. An adapter loading a fresh configuration can return `Cow::Owned` instead.

```rust
use std::{borrow::Cow, convert::Infallible};
use suitemod_platform_access::{
    Access, AccessError, Directory, Grants, Lookup, Membership, Permission, Policy,
};
use suitemod_platform_core::{Application, Configuration, Module, Platform};

#[derive(Clone, Copy)]
enum Staff { Enter, Export }

impl Permission for Staff {
    fn key(self) -> &'static str {
        match self {
            Self::Enter => "enter staff",
            Self::Export => "export staff",
        }
    }
}

struct Store {
    settings: Configuration,
    grants: Grants,
}

impl Directory for Store {
    type UserId = u64;
    type OrganizationId = u32;
    type Error = Infallible;

    fn lookup(&self, user: &u64, org: &u32, app: &str)
        -> Lookup<'_, u64, u32, Infallible>
    {
        if (*user, *org, app) != (7, 42, "staff") {
            return Ok(None);
        }
        Ok(Some(Membership {
            user: 7,
            organization: 42,
            application: "staff".into(),
            active: true,
            eligible: true,
            configuration: Cow::Borrowed(&self.settings),
            grants: self.grants.clone(),
        }))
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let application = Application::new("staff").with_module(Module::new("export"));
    let host = Platform::new([application], [])?;
    let policy = Policy::new("staff", Staff::Enter).module_action(Staff::Export, "export");
    let access = Access::new(host, [policy])?;
    let mut store = Store {
        settings: Configuration::default(),
        grants: Grants::default(),
    };
    access.platform().set_application(&mut store.settings, "staff", true)?;
    access.platform().update_modules(
        &mut store.settings, "staff", [("export".into(), true)].into(),
    )?;

    store.grants.direct.insert(Staff::Enter.key().into());
    store.grants.roles.insert("Manager".into(), [Staff::Export.key().into()].into());
    access.authorize(&store, &7, &42, "staff", Staff::Export)?;

    store.grants.roles.remove("Manager");
    access.enter(&store, &7, &42, "staff")?;
    assert_eq!(
        access.authorize(&store, &7, &42, "staff", Staff::Export),
        Err(AccessError::MissingPermission),
    );
    Ok(())
}
```

## Register the policy once

- Use stable permission strings from an application-owned enum. Every key has exactly one declaration across the installation. Conflicting declarations and missing module targets fail registration.
- Use `or_entry` for alternative entry permissions. Declare each action separately with `action` or `module_action`. Binding a module at startup lets every caller use the same prerequisite check.
- Register optional actions alongside their extension. The [example policy](../examples/directory/src/lib.rs) omits export from the base build. Dormant grants cannot register an action.
- Share the immutable `Access` instance between workers. It owns the validated installation. It holds no current account, session or organization settings.

## Resolve each request

1. Authenticate the user in the host. Pass their stable ID and the target organization to the operation. Obtain membership, active status, eligibility, current grants and settings from a trusted source. The example uses a synchronous in-memory directory.
2. Use `enter` for navigation. For an operation, call `authorize` directly. It checks entry and the action together with one lookup. An unregistered policy fails before lookup. A missing, inactive, mismatched or ineligible membership cannot authorize the operation.
3. A role contributes its current exact permission keys. Removing one source leaves other direct and inherited grants intact. A role name, prefix or wildcard gives no implicit access.
4. Scope records inside the application before reading or exporting them. The [demo](../examples/directory/src/main.rs) filters fictional rows before calling the formatter. For a write, load the latest state and authorize within the host's transaction. For deferred work, resolve access again at execution.

The [regression tests](../crates/platform-access/tests/access.rs) cover source failures separately from denials. Map diagnostic errors to an appropriate public response in the host. Do not expose directory internals.

## Connect Laravel Rust

The [web example](../applications/administration/README.md) uses Laravel's authenticated user and typed policies. The [repository](../applications/administration/src/repository.rs) performs the asynchronous database work inside a transaction. Its request-local result implements `Directory` for the synchronous [policy checks](../applications/administration/src/access.rs). Only the immutable installation and policy live in the service container. Every new request resolves its own grants.

The CLI keeps assignments in memory. The web example persists them in a disposable PostgreSQL database for the life of the demo. Staff organization grants are separate from the role and direct permission editors for the Administration sample applications.

## Administration scope

The [Administration host](../applications/administration/README.md) manages one shared directory. An active account needs either the protected Platform Administrator role with its complete grant set or explicit [delegated authority](../applications/administration/src/administration/authority.rs). A damaged administrator role fails closed. Only a full administrator can delegate. A scoped manager can suspend and restore existing memberships in selected organizations. The directory, grant editors, activity history and application settings each require separate authority. In fixture mode the Staff directory also requires organization membership and the Staff view policy. Export requires its own grant and enabled module. The standalone Staff example uses the Staff policies independently.

The [panel](../applications/administration/src/panel.rs) rechecks access to pages, Staff help, list queries and downloads. Application choices come from authorized destinations. The Applications configuration screen can include sample modules without a destination. [User and role queries](../applications/administration/src/administration/directory.rs) use a CSRF-protected POST with allowlisted sort and filter values. Each account shows its latest 100 history entries independently of the six recent changes on Home.

The [command handler](../applications/administration/src/administration.rs) rechecks authority under lock, protects the current account and standard role, compares the panel revision and writes history in the same transaction. Deactivate users to retain history. An unused custom role can be removed. The [HTTP tests](../applications/administration/smoke.py) exercise direct requests, revocation, conflicts and rollback.


### Review and synchronization

[Application registration](registration.md) supplies the grantable keys and role templates used by the host. The server checks the full module prerequisite chain when explaining an unavailable action. When a package leaves a build, existing role assignments can be retained or revoked. A removed role cannot be assigned to another user or copied between a global assignment and an organization membership. An unavailable direct grant can be kept or removed. Restoring a package can restore access from assignments that were kept, so review them before enabling the application again.

[Access review](../applications/administration/src/administration/review.rs) evaluates saved grants, entry requirements and enabled modules on the server. A local role contributes only within that membership. Staff uses its actual entry and export policy. The other sample application definitions illustrate configuration and grant decisions. They do not supply transaction endpoints. A consuming application must authorize every action and scope every query.

[Standard role synchronization](../applications/administration/src/administration/sync.rs) compares registered definitions with the saved grants. The operator reviews additions and removals in Applications. Applying the change preserves assignments and custom roles. A conflicting name blocks the entire operation. Preserve existing role identifiers and machine permission strings during upgrades.

## Host sign-in and authority

[Administration accounts](../applications/administration/ACCOUNTS.md) bind a provider issuer and subject to an existing ID. A successful sign-in does not grant an application permission. The host checks each provider session against the current binding, configured trust and local authority. An organization-scoped issuer cannot administer an account with wider authority. Use current membership and application checks for every page, command and download.

Keep account recovery separate from role management. Membership delegation does not authorize factor replacement. Assisted recovery needs independent approvals and cannot reset the protected administrator.

### Inbox and troubleshooting

The Administration host checks current authority on every inbox request. It takes the recipient from the authenticated session and scopes each read or mutation to that ID. A link from a notification confers no authority. **My assignments** shows only the signed-in account’s assignments. The protected administrator alone can inspect [operational reports](../applications/administration/ACCOUNTS.md#troubleshooting) or resend an invitation. A reviewer’s activity permission does not include these operations.
