# Suitemod Platform Administration

Manage accounts, roles, application modules and appearance with PostgreSQL, Inertia and React. The default local launcher loads fictional records. A separate build starts with one invited administrator. The default Inventory, Purchasing and Shipping examples illustrate configuration. The optional [Equipment lending demo](#try-equipment-lending) lets a clerk check out, renew and return equipment across two organizations.

![Administration users and role assignments](docs/users.png)

## Open Administration

Place `suitemod-ui` beside `suitemod-platform`. Install Node 24 with npm, rustup, a system linker, Python 3.10+ and local Docker with a Unix socket. From the Platform root run

```sh
./applications/administration/run.sh
```

Open the printed address and sign in as `avery@example.test` using the temporary password printed in your terminal. The first run builds dependencies and pulls PostgreSQL. Ctrl+C discards the demo database. Keep this checkout free of .env overrides. The demo uses port 8134 on loopback or selects a free port if that one is busy.

| Link under /administration | Try it |
| --- | --- |
| [home](docs/home.png) | Open a shortcut or follow an account link in the six latest saved changes. |
| [users](docs/users.png) | Search for Maya Chen. [Review access](docs/access.png) at `users/3/access`, remove Receiving clerk, save, then check which direct permission remains. |
| [roles](docs/roles.png) | Create a role and select Permissions. Save a grant and inspect it after reloading. |
| [applications](docs/applications.png) | Open Inventory and check dependencies before disabling a module. |
| [appearance](docs/appearance.png) | Preview a color before applying it. |

[Phone layout](docs/phone.png) · [Authorization rules](../../docs/access.md)

The demo preserves the original resource paths including `users/create`, `users/{id}/edit`, `roles/create`, `roles/{id}/edit` and `roles/{id}/permissions`. Use deactivation to preserve existing identities and history. It contains no migration of existing PHP installations.

## Review access across organizations

1. In **Users**, open Avery Morgan’s **Review access**. [Compare Staff at Harbor Works and Summit Studios](docs/organization-access.png). Both memberships allow entry. Only Harbor allows export.
2. Open a different user and select **Access**. Add a membership, open the member in [Organizations](docs/organization.png) and assign a local role. Return to the access review to see which actions are available in that organization. The global role editor shows which grants would be added or lost before saving.
3. To delegate, open **Administrative responsibilities**. Selecting a single organization lets the person suspend and restore existing memberships there. Grant directory review, profile management, global role assignment and application settings individually. Changes end the affected person’s sessions. Clear their responsibilities before editing their account.
4. In **Activity history**, filter the latest 100 changes by date, actor, account or permission. Open a row to compare saved values. Account names and email values are excluded from change snapshots. The display resolves current names from the directory.
5. In **Applications → Administration**, review differences from installed standard roles. Only a full administrator can apply changes. An unexpected custom role with the same name must be resolved first.

Use the [account menu](docs/security.png) to manage passkeys, an authenticator, recovery codes and browser sessions. Sample accounts start with password-only access. Enroll an authenticator to see the second screen after the password. The launcher prints the temporary mail folder. No messages leave the demo. See [account settings](ACCOUNTS.md) for the private installation, delivery worker and provider configuration.

## Review a notification

Open the bell to filter unread items, mark a message read or unread, dismiss it or mark the current inbox read. A closed envelope means unread. Opening a notification marks it as read. Select the open envelope to mark it unread again. An access update opens **My profile → My assignments**. A security alert opens **Security & sessions**, where a verified account can opt in to access emails. **What’s new** contains release notes. Saving a form shows temporary feedback.

For a missing invitation, open the person’s details under **Users**. A protected administrator can replace a pending invitation after one minute. Use **Troubleshooting** to investigate failures in [account delivery](ACCOUNTS.md#troubleshooting).

## Switch applications and organizations

Open [Current application](docs/switch.png) and choose [Staff directory](docs/staff.png). Change **Organization** from Harbor Works to Summit Studios. The people and available actions change together. The CSV export at Harbor Works includes the full organization, even when search narrows the display. Staff is a working read and export example. Use **Applications** in Administration to configure the sample modules.

When only one application is available, its name appears without a menu. Choose **Go to page** or press **Ctrl+K** or **⌘K**. Type part of a page name, use the arrow keys and press Enter. Escape closes the finder.

## Work with records

Select a name in Users or Roles & permissions to open [user details](docs/user-view.png) or [role details](docs/role-view.png). The pencil on the right opens the editor. **Review access** (shield) and **Permissions** (key) take you directly to the grants. On narrow screens these actions use icons with accessible names. Protected records have no pencil.

Open [More actions](docs/actions.png) to copy an email address or a link to a role. Changing account status asks for confirmation and preserves roles and history. You can delete a custom role only when nobody holds it. With the keyboard, press Enter on More actions, use the arrow keys to select an item and Escape to return to the button.

## Return to a list

Use the breadcrumb to return to the same search, filters, sort and page in this tab. The server returns ten records per page. In **View**, pick columns and save a named filter, sort order and layout. These preferences stay in this browser for the signed-in account. Saved views exclude typed search text and page numbers. On a phone, use [View → Sort by](docs/mobile-view.png).

An unsaved change to a profile, role, access grant or module setting shows a reminder beside the save controls. The browser can warn before leaving. Appearance previews deliberately follow you across pages until saved or discarded.

## Separate Staff example

Run `./applications/administration/run.sh --staff` without Node or either UI checkout. In the [Staff directory](docs/directory.png), Avery can export CSV at Harbor Works. Switch to Summit Studios to see exports disabled. Sign in as `sam@example.test` with the same password to try a reader account. Direct downloads at Harbor return 403 for Sam. Summit returns 404.

## Try Equipment lending

From the Platform root run `./applications/administration/run.sh --lending` with the same prerequisites as Administration. This creates a separate, disposable database with fictional equipment and members. Use the printed temporary password for each account.

1. Sign in as the Harbor Works clerk, `sam@example.test`. Choose **Equipment lending** from the application switcher. Filter by **Available**, choose **Check out** for an item and select Maya Chen, a member of Harbor Works. The loan is due in seven days.
2. In a private browser window sign in as the borrower, `maya@northline.test`. Open the notification and check the item under **My profile → My equipment**. Maya can see her own loans. She cannot open the register.
3. As the clerk, renew the loan once and verify the new date. Confirm the return. The asset becomes available again and the completed loan stays in the database. Choose **Page help → Start guided tour** to locate the organization, filters and search box.
4. Sign in as `avery@example.test`. This administrator has separate clerk assignments in both organizations. Switch to Summit Studios and look up tag **CAM-014**. The same tag identifies a different camera at Harbor Works.

![Harbor Works register showing an overdue camera, active loans, available equipment and actions for each item](docs/lending.png)

For a clean host, build with `cargo build --locked --features lending` in this directory. Follow the [account setup](ACCOUNTS.md) and [registration guide](../../docs/registration.md). Activate Equipment lending under **Applications**, then assign **Equipment clerk** to a member through **Organizations**. For a borrower who only needs personal access, grant **enter lending** and an active membership. A direct grant applies across eligible memberships. Use a scoped role for a single organization.

## Start without fixtures

Build the UI packages first with `npm ci` and `npm run build` in each of `suitemod-ui/packages/guidance`, `suitemod-ui/packages/admin` and this directory. Then run `cargo build --locked --features admin`. The `fixtures` feature adds sample applications, Staff routes and a test-only password path. The local demo and preview bundle always enable fixtures.

Follow [Configure Administration accounts](ACCOUNTS.md) with the [example environment](accounts.env.example). Run `accounts:check` before seeding. The seeder refuses an existing directory. The first invitation sets up the administrator’s password, authenticator, single-use codes and separate emergency key.

**Authentication** shows the installation’s sign-in options, callback URL and configuration problems. **Troubleshooting → Email delivery** shows recent account messages and lets a protected administrator replace an outstanding code. Both views are restricted. Credentials stay in the server environment.

External sign-in is optional. Leave `SUITEMOD_GATEWAY_KEY` unset unless the host sits behind a trusted gateway that authenticates the issuer, enforces MFA, replaces both incoming `X-Suitemod-Subject` and `X-Suitemod-Gateway` headers and prevents direct access. Configure a private random shared value of at least 32 bytes. Provision the exact issuer-qualified subject in `platform_identity.external_subject` for an existing account. The POST uses the normal CSRF form. There is no email matching, automatic user creation or built-in identity provider.

The base catalog contains Administration only. [Register an application](../../docs/registration.md) through the [host composition](src/applications.rs). Its package owns the modules, actions and standard roles. Protect business operations with the [authorization rules](../../docs/access.md). This is a development build with no production rollout or PHP data migration.

## Verification

From the Platform root, install Chromium once and run the checks in order.

```sh
(cd applications/administration && npm ci && npx playwright install chromium)
./applications/administration/run.sh --test
./applications/administration/run.sh --test-install
./applications/administration/run.sh --test-lending
./applications/administration/run.sh --test-admin
```

These checks exercise real sessions against disposable PostgreSQL. An intentional constraint failure tests history rollback. Admin also checks the frontend packages and runs the browser workflows.

### What the account tests cover

| Local check | What it verifies |
| --- | --- |
| [Clean installation](install_check.py) | Invitation, separate password and MFA steps, reset without removing MFA, trusted gateway mapping, lost-device recovery and offline administrator recovery. |
| [External registration](lending_check.py) | A clean installation with a separately defined application, inactive defaults, standard grants and no automatic user assignments. |
| [Lending transactions](lending_demo_check.py) and [browser checks](tests/lending.spec.ts) | Organization isolation, stale requests, concurrent checkout, revocation, rollback, personal notifications, help, keyboard-accessible forms and phone layout. |
| [Mail](delivery_check.py) | A disposable outbox, expired leases, stale codes, signed webhooks with altered bodies, conflicting headers and timestamps outside the acceptance window, duplicate events and suppression. Only the private file worker runs. |
| [Inbox and reports](smoke.py) | Recipient isolation, paging, concurrent arrivals, delegated access, HTTP error reporting and rollback when the history write fails. |
| [Identity services](identity_check.py) | Local authorization code flow, PKCE, discovery endpoint checks, single audience, invalid signatures, state and nonce, tenant and domain checks, MFA, overlapping key rotation, outage, revoked access, invitation replacement, email opt-in and retention. |
| [Browser](tests/identity.spec.ts) | Installation settings, virtual passkeys, troubleshooting tabs, keyboard and mobile inbox workflows and recovery after a failed preference save. |

The Administration checks reject an active Chrono dependency, including build and test dependencies. Cargo can retain the optional `serde_with` adapter in the lockfile for WebAuthn. To investigate a warning, run `cargo tree --locked --all-features --target all --invert chrono` here and check each host variant with the commands above. Keep the original audit finding visible.

An authorized pilot still needs a real mailbox and tenant. Confirm provider settings, offboarding, emergency access and accessibility on supported devices before relying on this development host.

After a rebuild restart the local preview to use new templates and assets. Keep
the session database, mail directory and encryption key out of shared reports.

## Try contextual help

From Home choose **Page help → Start guided tour**. Follow **Review user access**
to Users, check for an existing account and select **Next → New user**.
The directory tour ends there. The amber alert and icon mark required
actions. Opening a different guide always requires an explicit start.

![The tour highlights Review user access on Home](docs/tour-start.png)

![The same tour continues in Users with step 2 of 3](docs/tour-directory.png)

Start the separate profile tour from Page help.
Enter a fictional name and an incomplete email. Correct the email, pause
with Escape, then resume. Finishing leaves the form unsaved. Try **Show me**
to highlight a field and open the article in a separate tab.

![A checklist alongside an unsaved profile](docs/guidance.png)

Search **Help center** by task or module. Bookmark
`/administration/help?guide=sources` to return to the access explanation.
The [guides](resources/documentation/guides.json), [announcements](resources/documentation/releases.json)
and [earlier notes](resources/documentation/updates.md) are compiled into the server.
The [endpoint](src/panel.rs) rechecks authorization, including access to Staff.
The dashboard records each latest visible release once per administrator
in PostgreSQL. The interface follows English or Spanish browser preferences.
The sample articles are in English.

![The profile tour waits for a valid email](docs/tour.png)

![Help Center articles grouped by module with search and a module filter](docs/help-center.png)

Browse the grouped list or search across modules. Minimize the drawer to return
to a draft, then restore it to pick up the same search and article. Opening an
article never starts a tour. Instructions follow the active field on desktop
and use the opposite edge of the screen on a phone.

The Admin integration uses the optional Guidance entry point.
After building Guidance, run `node ../../../suitemod-ui/packages/guidance/scripts/guide.mjs check resources/documentation --strict`
from this directory. Compare the [expected tasks](resources/documentation/workflows.json)
with the routes in the HTTP test. No MCP listener is enabled in this example.

The [accessibility checks](tests/accessibility.spec.ts) exercise rendered pages with axe in Chromium. They complement the keyboard and form workflows. The optional Suitemod Quality checkout runs these workflows with `./check full --target platform`.

## Package a local preview

On Linux x86_64 with binutils and tar, run the following from this directory.

```sh
./run.sh --test-bundle
preview=$(mktemp -d target/review.XXXXXXXX)
tar -xzpf target/suitemod-preview-linux-x86_64.tar.gz -C "$preview"
python3 "$preview/suitemod-preview/preview.py"
```

The [packager](bundle.py) builds the populated demo, strips its development binary, packages only the required web assets, templates and launcher files, extracts the archive into a fresh directory and runs the Chromium suite against Docker Compose. The archive is replaced only after these checks pass. Use `./run.sh --bundle` to build without exercising the preview.

Extract the locally built archive into a fresh folder with its original file permissions. The unprivileged container user needs read access to assets and execute access to the binary. After extraction, only Python and Docker with Compose are required. See the [preview instructions](PREVIEW.md) for versions and shutdown. This demo contains fictional administrator accounts and ephemeral storage. Never run it as a public service.
