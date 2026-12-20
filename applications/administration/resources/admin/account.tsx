import { NotificationPreferences } from "./notifications";
import { Button, Input } from "@suitemod/admin";
import { useState } from "react";
import { root, type Context, toggle } from "./types";
import { Draft } from "./drafts";
const powers = [
  ["recovery", "Verify account recovery with a second officer"],
  ["review", "Read the directory, access records and activity history"],
  ["profiles", "Invite users, edit names and change account status"],
  ["access", "Assign existing application roles across organizations"],
  ["applications", "Configure applications, modules and appearance"],
];
export function Delegate({
  model,
  busy,
  save,
}: Pick<Context, "model" | "busy" | "save">) {
  const prev = model.delegation;
  const [rights, grant] = useState(prev?.powers ?? []);
  const [orgs, choose] = useState(prev?.organizations ?? []);
  const changed =
    JSON.stringify([rights, orgs]) !==
    JSON.stringify([prev?.powers ?? [], prev?.organizations ?? []]);
  const id = model.people[0].id;
  if (
    !model.authority.root ||
    model.protected ||
    !model.people[0].active ||
    id === model.actor
  )
    return null;
  return (
    <details className="box">
      <summary>Administrative responsibilities</summary>
      <p>
        Grant only what this person needs. Saving signs them out. Clear all
        selections to remove administrative access before editing their account.
      </p>
      <h3>Across all organizations</h3>
      {powers.map(([key, label]) => (
        <label className="toggle" key={key}>
          <input
            type="checkbox"
            checked={rights.includes(key)}
            onChange={() => grant(toggle(rights, key))}
          />
          {label}
        </label>
      ))}
      {!!model.organizations?.length && (
        <>
          <h3>Suspend or restore existing memberships</h3>
          {model.organizations.map((o) => (
            <label key={o.id} className="toggle">
              <input
                type="checkbox"
                checked={orgs.includes(o.id)}
                onChange={() => choose(toggle(orgs, o.id))}
              />
              {o.name}
            </label>
          ))}
        </>
      )}
      <div className="actions">
        <Draft changed={changed} />
        <Button
          disabled={!changed || busy}
          onClick={() => {
            if (
              confirm(
                "Change administrative access for " +
                  model.people[0].name +
                  "?",
              )
            )
              void save({
                kind: "delegate",
                id,
                powers: rights,
                organizations: orgs,
              });
          }}
        >
          Save responsibilities
        </Button>
      </div>
    </details>
  );
}
function device(agent: string | null) {
  if (!agent) return "Unknown device";
  const browser = [
    ["Edg/", "Edge"],
    ["Firefox/", "Firefox"],
    ["Chrome/", "Chrome"],
    ["Safari/", "Safari"],
  ].find(([key]) => agent.includes(key))?.[1];
  const platform = [
    "iPhone",
    "iPad",
    "Android",
    "Macintosh",
    "Windows",
    "Linux",
  ].find((os) => agent.includes(os));
  return (
    [browser, platform === "Macintosh" ? "macOS" : platform]
      .filter(Boolean)
      .join(" on ") || "Unknown device"
  );
}
function MyAssignments({ model }: Pick<Context, "model">) {
  const own = model.assignments;
  if (!own) return null;
  return (
    <section className="box" id="assignments">
      <h2>My assignments</h2>
      <p>
        These are your current assignments. Access also depends on which
        applications and modules are enabled.
      </p>
      {!!own.roles.length && (
        <p>
          <strong>Roles</strong> · {own.roles.join(", ")}
        </p>
      )}
      {!!own.direct.length && (
        <p>
          <strong>Direct permissions</strong> · {own.direct.join(", ")}
        </p>
      )}
      {powers
        .filter(([key]) => model.authority.powers.includes(key))
        .map(([key, label]) => (
          <p key={key}>{label}</p>
        ))}
      {!!model.authority.organizations.length && (
        <p>
          Membership management for {model.authority.organizations.length}{" "}
          selected{" "}
          {model.authority.organizations.length === 1
            ? "organization"
            : "organizations"}
        </p>
      )}
      {own.memberships.map((membership) => {
        const roles = [...membership.roles, ...membership.staff];
        return (
          <div className="review" key={membership.name}>
            <h3>{membership.name}</h3>
            <p>
              {membership.active ? "Active membership" : "Inactive membership"}
            </p>
            {!!roles.length && <p>Roles · {roles.join(", ")}</p>}
            {!!membership.direct.length && (
              <p>Direct permissions · {membership.direct.join(", ")}</p>
            )}
          </div>
        );
      })}
    </section>
  );
}
export function Account({
  model,
  busy,
  save,
  csrf,
  notify,
  security,
}: Context & { security?: boolean }) {
  const info = model.security!;
  const [name, rename] = useState(model.actorName);
  if (!security)
    return (
      <div className="sm-reading">
        <h1>My profile</h1>
        <section className="box">
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void save({ kind: "own_profile", name });
            }}
          >
            <label htmlFor="display-name">
              Display name
              <Input
                id="display-name"
                required
                maxLength={100}
                minLength={2}
                value={name}
                onChange={(e) => rename(e.target.value)}
              />
            </label>
            <p>
              {info.email} · {info.verified ? "Verified" : "Unverified"}
            </p>
            <div className="actions">
              <Draft changed={name !== model.actorName} />
              <Button disabled={busy || name === model.actorName}>
                Save changes
              </Button>
              <a href={root + "security"}>Security &amp; sessions</a>
            </div>
          </form>
        </section>
        {model.loans && (
          <section className="box" id="loans">
            <h2>My equipment</h2>
            {model.loans.length === 0 ? (
              <p>You have no equipment checked out.</p>
            ) : (
              model.loans.map((loan) => (
                <p key={loan.organization + ":" + loan.tag}>
                  <strong>{loan.name}</strong> · {loan.tag} ·{" "}
                  {loan.organization} · Due{" "}
                  <time dateTime={loan.due}>{loan.due}</time>
                </p>
              ))
            )}
          </section>
        )}
        <MyAssignments model={model} />
      </div>
    );
  return (
    <div className="sm-reading">
      <h1>Security &amp; sessions</h1>
      <section className="box">
        <h2>Sign-in methods</h2>
        <div className="review">
          <h3>{info.email}</h3>
          {!info.verified && (
            <p>Verify this address to enable password recovery.</p>
          )}
          {info.verified ? (
            <p>Email verified</p>
          ) : (
            <form method="post" action={root + "verify"}>
              <input type="hidden" name="_token" value={csrf} />
              <Button variant="outline">Send verification code</Button>
            </form>
          )}
        </div>
        {info.external && <p>Organization sign-in linked</p>}
        {info.only ? (
          <p>Contact your organization to recover access.</p>
        ) : (
          <>
            <div className="review">
              <h3>Authenticator app</h3>
              {info.mfa ? (
                <>
                  <p>Enabled · {info.remaining} recovery codes left</p>
                  <div className="actions">
                    <a href={root + "replace"}>Replace authenticator</a>
                    <a href={root + "codes"}>Generate new codes</a>
                  </div>
                </>
              ) : (
                <a href={root + "enroll"}>Connect an authenticator</a>
              )}
            </div>
            {info.verified && (
              <a href={root + "recover"}>Reset password by email</a>
            )}
          </>
        )}
        {(model.authority.root ||
          model.authority.powers.includes("recovery")) && (
          <div className="review">
            <a href={root + "assist"}>Approve account recovery</a>
          </div>
        )}
      </section>
      {!info.only && (info.available || info.keys.length > 0) && (
        <section className="box">
          <h2>Passkeys</h2>
          <p>
            Sign in using your device PIN, fingerprint or face. Removing a
            passkey signs you out everywhere.
          </p>
          {info.keys.map((k) => (
            <div key={k.id} className="review delivery-row">
              <div>
                <h3>{k.label}</h3>
                <p>
                  {k.used ? "Last used " + k.used + " UTC" : "Not used yet"}
                </p>
              </div>
              <a
                href={root + "remove?key=" + k.id}
                aria-label={"Remove " + k.label}
              >
                Remove
              </a>
            </div>
          ))}
          {info.available && info.keys.length < 10 && (
            <a href={root + "register"}>Add a passkey</a>
          )}
        </section>
      )}

      <NotificationPreferences model={model} csrf={csrf} notify={notify} />
      <section className="box">
        <h2>Active sessions</h2>
        {info.sessions.map((s, i) => (
          <div className="review" key={i}>
            <h3>{s.current ? "This browser" : "Other session"}</h3>
            <p title={s.agent ?? undefined}>{device(s.agent)}</p>
            <small>Last seen {s.seen} UTC</small>
          </div>
        ))}
        {!info.sessions.length && <p>No recent session activity.</p>}
        <Button
          disabled={busy || !info.sessions.some((s) => !s.current)}
          onClick={() => save({ kind: "revoke_sessions" })}
        >
          Sign out other sessions
        </Button>
      </section>
    </div>
  );
}
function describe(value: unknown): string {
  if (value == null) return "None";
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (Array.isArray(value)) return value.map(describe).join(", ") || "None";
  if (typeof value === "object")
    return (
      Object.entries(value)
        .map(([k, v]) => k + " · " + describe(v))
        .join(" / ") || "None"
    );
  return String(value);
}
export function Activity({ model }: Context) {
  const [query, find] = useState("");
  const [kind, choose] = useState("");
  const [date, onDate] = useState("");
  const rows = model.history.filter(
    (row) =>
      (!kind || row.detail.kind === kind) &&
      row.occurred.startsWith(date) &&
      JSON.stringify(row).toLowerCase().includes(query.trim().toLowerCase()),
  );
  return (
    <>
      <div className="title">
        <h1>Activity history</h1>
      </div>
      <section className="box">
        <p>
          Search the latest 100 changes by actor, account, application or
          permission.
        </p>
        <div className="history-filter">
          <Input
            type="search"
            aria-label="Search activity"
            placeholder="Search activity"
            value={query}
            onChange={(e) => find(e.target.value)}
          />
          <select
            aria-label="Change type"
            value={kind}
            onChange={(e) => choose(e.target.value)}
          >
            <option value="">All changes</option>
            {[
              ...new Set(
                model.history.map((e) => e.detail.kind).filter(Boolean),
              ),
            ].map((k) => (
              <option key={k}>{k}</option>
            ))}
          </select>
          <Input
            type="date"
            aria-label="Date in UTC"
            value={date}
            onChange={(e) => onDate(e.target.value)}
          />
        </div>
        {rows.map(({ actor, occurred, action, detail, subject }, i) => (
          <details
            className="member"
            key={occurred + action + i}
            name="activity"
          >
            <summary>
              {action}
              {subject && " · " + subject}
              <small>
                {actor} · {occurred} UTC
              </small>
            </summary>
            {detail.organization && (
              <p>
                <a
                  href={root + "organizations/" + detail.organization + "/view"}
                >
                  Organization #{detail.organization}
                </a>
              </p>
            )}
            {detail.target && <p>Record #{detail.target}</p>}
            {detail.before != null || detail.after != null ? (
              <>
                <p>
                  <b>Before</b> · {describe(detail.before)}
                </p>
                <p>
                  <b>After</b> · {describe(detail.after)}
                </p>
              </>
            ) : (
              <p>Account details are private.</p>
            )}
          </details>
        ))}
        {!rows.length && <p>No matching activity.</p>}
      </section>
    </>
  );
}
