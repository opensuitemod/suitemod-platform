# Configure Administration accounts

For a local tour, run `./run.sh --admin`. The launcher supplies sample users, a temporary password and a private mail folder. It prints a localhost URL, which enables passkeys in supporting browsers. Closing the launcher discards this data.

## Configure a private installation

Use the [build without fixtures](README.md#start-without-fixtures). The web process, migration commands and mail worker use the same environment. For a local installation, copy the example once into a private file, or supply the same variables through your service manager.

```sh
test ! -e accounts.env && install -m 600 accounts.env.example accounts.env
```

Edit `accounts.env`. Set the public HTTPS origin without a path, the connection string of a PostgreSQL database you own and a stable private Laravel key. For a new installation generate the key once in a private terminal using `printf 'base64:' && openssl rand -base64 32`. Keep a separate secure backup. Changing the key without migrating existing encrypted data can make enrolled authenticators and pending messages unusable.

```sh
set -a
. ./accounts.env
set +a
bin=./target/debug/suitemod-administration
install -d -m 700 "$SUITEMOD_MAIL_DIR"  # File delivery only
"$bin" accounts:check
```

Only source a file you control. Start a clean shell before switching profiles. The check reads local account settings and prints configuration problems without contacting a provider. Database connectivity, certificates, DNS and message arrival require separate verification. Run migrations against the intended database. On a new, empty installation only, set the first administrator’s real address for one seed command.

```sh
"$bin" migrate
SUITEMOD_BOOTSTRAP_EMAIL=operator@example.test "$bin" db:seed
```

Use the invitation at `/administration/claim` within 30 minutes. Set a password, confirm the authenticator and save the recovery codes. Store the offline emergency key separately. On subsequent sign-ins, enter the [password first](docs/sign-in.png), then a [new six-digit code](docs/authenticator.png). The second step expires after five minutes. A password alone does not open the dashboard.

## Choose email delivery

| Mode | Settings | What happens |
| --- | --- | --- |
| Private files | `SUITEMOD_MAIL=file` and `SUITEMOD_MAIL_DIR` | Writes private .eml files after commit. Keep the folder outside the web root and remove consumed or expired files. |
| Resend | `SUITEMOD_MAIL=resend`, `MAIL_FROM_ADDRESS`, `RESEND_KEY` | Sends over HTTPS. Configure a verified transactional domain, SPF, DKIM and DMARC. Disable tracking. |
| SMTP | `SUITEMOD_MAIL=smtp`, sender, host, username and password | Requires STARTTLS on port 587 by default. Port 465 uses implicit TLS. SMTP has no guaranteed retry deduplication. |

For remote delivery, run a supervised worker with the same build and secrets. No Redis service is required.

```sh
SUITEMOD_WORKER=continuous "$bin" accounts:deliver
```

Alternatively schedule `accounts:deliver` every minute. It handles up to 100 jobs per run. Also schedule cleanup in file mode for expired challenges and retained metadata. Keep the same transport until pending messages finish. The worker leases a job for two minutes, retries temporary failures with backoff up to six attempts, and discards expired or revoked codes. A message already in transit may still arrive. Redemption checks the outstanding code again.

For Resend, register **POST /api/accounts/webhook** on the public origin and supply `RESEND_WEBHOOK_SECRET`. Enable delivered, bounced, complained and failed events. Forward the body unchanged with one each of `svix-id`, `svix-timestamp` and `svix-signature`. The receiver uses Standard Webhooks to verify those fields and the raw body. It rejects mixed header names and timestamps more than five minutes from the server clock, then deduplicates verified event IDs. Permanent bounces and complaints suppress further messages to that address. See [webhook verification](https://resend.com/docs/webhooks/verify-webhooks-requests) and [idempotency](https://resend.com/docs/dashboard/emails/idempotency-keys).

Check **Troubleshooting → Email delivery** for recent messages, attempts and failures. Investigate stalled jobs, suppressions and mismatched worker settings. Accepted means the provider accepted the request. Use an authorized test inbox to check receipt. Resending replaces an outstanding invitation, verification or reset code after one minute.

## Troubleshooting

Only protected administrators can open these pages. Search by page name or open **Troubleshooting** from the sidebar.

- **Logs** lists up to 100 HTTP 5xx and 429 responses seen by the web middleware in the last 30 days. Filter by UTC time, area or status. Match those fields to the operator’s server logs for more detail. Requests that never reach the middleware and failures during a database outage may be absent. No request data or stack traces appear in this view.
- **Failed jobs** shows up to 100 account mail failures, suppressions, retries and jobs overdue by more than five minutes. Check the worker and transport before replacing a code. Other job systems have no connection to this view.
- **Email delivery** shows the latest 100 account messages. Open a recipient’s profile to check an invitation. Replacing it invalidates the previous code. A suppressed address cannot receive a replacement.

Use **Activity history** to review administrative changes. The bell only shows events for the current account. The host writes notifications in the same transaction as account changes. The badge refreshes when returning to the tab or opening the inbox. A verified user can opt in to email for role, membership and delegation changes. Changing the address clears that preference. Security messages remain independent.

Run `accounts:deliver` regularly even on file-based installations for cleanup. It removes read notifications after 90 days and operational records after 30 days. Unread items remain until read or dismissed. Dismissal removes the inbox item without changing the audit record.

## Connect one OpenID Connect provider

1. Create a confidential web client. Register the exact callback shown in **Authentication**, normally `https://admin.example.test/administration/oidc/callback`. Use an HTTPS issuer with discovery, the authorization code flow, S256 PKCE and HTTP Basic client authentication at the token endpoint. Redact callback query strings from reverse-proxy logs.
2. Fill in issuer, client ID, client secret and scope. Set a tenant-specific issuer and matching UUID for Microsoft Entra or the hosted domain for Google Workspace. Use the exact issuer and subject from the provider. Never provision by email.
3. Set `SUITEMOD_OIDC_SCOPE` to trusted organization IDs, for example `1,2`. This mode accepts only organization managers whose entire current scope and active memberships fit the list. Any wider grant blocks provider access. Use `installation` only for a provider trusted across the whole installation. Protected central administrators also require `SUITEMOD_OIDC_CENTRAL=allow` and must retain local access.
4. By default the provider sign-in also requires a local authenticator. Configure `SUITEMOD_OIDC_ACR` only after agreeing on a specific MFA assurance value with the provider. The signed claim must match exactly. An arbitrary successful login is insufficient.
5. Run `accounts:check`, restart the host, then provision an existing enabled administrative account. Substitute its numeric ID and exact case-sensitive provider subject. This revokes existing sessions and pending challenges.

```sh
SUITEMOD_USER_ID=42 SUITEMOD_SUBJECT='provider-subject' "$bin" accounts:link
```

The host requests only the `openid` scope. The issuer must put the subject, issued-at time, expiry, nonce and any required tenant, domain or assurance claims in the signed ID token. The audience must identify this client alone. The host never imports profile fields from UserInfo. Publish new signing keys alongside the old ones at least 30 seconds before switching, so cached key sets can expire.

The default is mixed sign-in. Add `SUITEMOD_LOGIN_MODE=sso` to that single command for a provider-only user with provider-managed MFA. Provider-only accounts cannot use a password, invitation, passkey, trusted header or local recovery as an alternative. Direct them to their provider for recovery. Keep an independent protected administrator and rehearse a provider outage before enforcing SSO.

The session uses the host inactivity limit, 120 minutes by default. The host rechecks the binding and scope on requests. It does not poll the provider for a disabled account. Offboard in both systems, remove local delegations and deactivate the local account immediately. Do not delete a provider-only mapping to disable access, as removing the restriction could reopen local sign-in. Use an established identity broker for SAML or LDAP. The optional legacy trusted gateway has its own [deployment requirements](README.md#start-without-fixtures).

## Recover access

- **Forgot password** sends a reset to a verified address. It preserves the authenticator. The same form can replace an expired invitation.
- **Security & sessions** lets the owner add a passkey, regenerate recovery codes after fresh proof or replace a working authenticator. Confirm the new app before removing the old one. Regeneration invalidates all old codes, including a previous offline key.
- **Lost your authenticator?** appears on the second sign-in screen. Use the password and a saved code. This immediately suspends sign-in and invalidates existing sessions, links and passkeys. Confirm a new app within five minutes and save the new codes. If interrupted, restart at `/administration/lost` with another unused code.
- **Assisted recovery** requires two different authorized officers to verify the same owner under an established institutional procedure within 30 minutes. Assign this responsibility explicitly. The second approval suspends access and issues a setup code to the verified address. Ordinary membership managers cannot approve. Protected administrators are excluded.
- **Offline administrator recovery** requires server access and the separate emergency key. In a private console, run `"$bin" accounts:emergency < /private/path/to/key` using a protected file containing only the key. Keep terminal output private. Enter the resulting one-use code at `/administration/claim` within 30 minutes, choose a new password and confirm a new authenticator. Rehearse this procedure on a disposable installation. Never send keys to support.

These workflows use [NIST recovery guidance](https://pages.nist.gov/800-63-4/sp800-63b.html#account-recovery), [OWASP MFA guidance](https://cheatsheetseries.owasp.org/cheatsheets/Multifactor_Authentication_Cheat_Sheet.html), [OpenID Connect Core](https://openid.net/specs/openid-connect-core-1_0.html) and [OAuth security guidance](https://www.rfc-editor.org/rfc/rfc9700.html) as design references. No assurance certification is claimed.
