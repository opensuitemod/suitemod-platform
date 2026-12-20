import { Delegate } from "./account";
import { Memberships } from "./organizations";
import { Draft, differences } from "./drafts";
import { useState } from "react";
import { Button } from "@suitemod/admin";
import { can, root, toggle, type Context, type Person } from "./types";

export function Access({
  model,
  user,
  save,
  busy,
}: { user: Person } & Context) {
  const [roles, select] = useState(user.roles);
  const [direct, grant] = useState(user.direct);
  const count =
    differences(user.roles, roles) + differences(user.direct, direct);
  const installed = new Set(model.apps.map((app) => app.id));
  const dormant = user.direct.filter(
    (key) => !model.apps.some((app) => app.permissions.includes(key)),
  );
  const locked =
    model.protected ||
    model.restricted ||
    !can(model, "access") ||
    (model.apps.length < 2 && !user.roles.length && !user.direct.length);
  const keys = (ids: number[], extra: string[]) =>
    new Set([
      ...model.roles
        .filter((r) => ids.includes(r.id))
        .flatMap((r) => r.permissions),
      ...extra,
    ]);
  const current = keys(user.roles, user.direct),
    proposed = keys(roles, direct);
  const gained = [...proposed].filter((p) => !current.has(p)),
    lost = [...current].filter((p) => !proposed.has(p));
  const history = model.history.filter((e) => e.subject_id === user.id);
  return (
    <>
      <section data-guide="sources" className="box">
        <h2>Application access</h2>
        {count > 0 && (
          <p>
            Showing saved access. Save your changes to update these permissions.
          </p>
        )}
        {model.review?.map((a) => (
          <div key={a.name} className="review">
            <h3>
              {a.name}{" "}
              <span className="badge">
                {a.reason ? "Cannot enter" : "Can enter"}
              </span>
            </h3>
            {a.reason && <p>{a.reason}</p>}
            {a.sources.map((r) => (
              <p key={r.id}>
                <strong>{r.name}</strong> ·{" "}
                {r.permissions.join(", ") || "No permissions"}
              </p>
            ))}
            {!!a.direct.length && (
              <p>
                <strong>Direct permissions</strong> · {a.direct.join(", ")}
              </p>
            )}
            {!a.reason &&
              a.actions
                .filter((k) => k.reason)
                .map((k) => (
                  <p key={k.key}>
                    {k.key} · {k.reason}
                  </p>
                ))}
          </div>
        ))}
        {!model.review?.length && (
          <p>No roles or direct permissions assigned.</p>
        )}
      </section>
      <Memberships model={model} save={save} busy={busy} />
      <Delegate model={model} save={save} busy={busy} />
      {!locked && (
        <>
          <section data-guide="roles" className="box">
            <h2>Roles</h2>
            <p>These assignments apply across organizations.</p>
            <div className="choices">
              {model.roles
                .filter(
                  (r) =>
                    r.application !== "administration" &&
                    (installed.has(r.application) || user.roles.includes(r.id)),
                )
                .map((r) => (
                  <label key={r.id}>
                    <input
                      type="checkbox"
                      checked={roles.includes(r.id)}
                      onChange={() => select(toggle(roles, r.id))}
                    />
                    {r.name}
                    {!installed.has(r.application) &&
                      " (application unavailable)"}
                  </label>
                ))}
            </div>
          </section>
          <section data-guide="direct" className="box">
            <h2>Direct permissions</h2>
            {dormant.length > 0 && (
              <details>
                <summary>Unavailable permissions</summary>
                <p>
                  Removing a saved assignment prevents it from returning when
                  the package is reinstalled.
                </p>
                {dormant.map((key) => (
                  <label key={key}>
                    <input
                      type="checkbox"
                      disabled={!model.authority.root}
                      checked={direct.includes(key)}
                      onChange={() => grant(toggle(direct, key))}
                    />
                    {key}
                  </label>
                ))}
              </details>
            )}
            {model.apps
              .filter((a) => a.id !== "administration")
              .map((a) => (
                <details key={a.id}>
                  <summary>{a.label}</summary>
                  <div className="choices">
                    {a.permissions.map((p) => (
                      <label key={p}>
                        <input
                          type="checkbox"
                          disabled={!model.authority.root}
                          checked={direct.includes(p)}
                          onChange={() => grant(toggle(direct, p))}
                        />
                        {p}
                      </label>
                    ))}
                  </div>
                </details>
              ))}
          </section>
          {count > 0 && (
            <div className="box" aria-live="polite">
              <h3>Permission changes</h3>
              <p>Added · {gained.join(", ") || "None"}</p>
              <p>Removed · {lost.join(", ") || "None"}</p>
              <p>Entry and module requirements still apply.</p>
            </div>
          )}
          <div className="actions">
            <Draft changed={count > 0}>
              {count} unsaved {count === 1 ? "change" : "changes"}
            </Draft>
            <Button
              disabled={busy}
              onClick={() =>
                save({ kind: "access", id: user.id, roles, direct })
              }
            >
              Save changes
            </Button>
            <a href={root + "users"}>Cancel</a>
          </div>
        </>
      )}
      {can(model, "review") && (
        <section className="box">
          <h2>Access history</h2>
          {history.length === 100 && <p>Showing the latest 100 changes.</p>}
          {history.map((e, i) => (
            <p key={i}>
              {e.action} · {e.actor} · {e.occurred} UTC
            </p>
          ))}
          {!history.length && <p>No recorded changes for this account.</p>}
        </section>
      )}
    </>
  );
}
