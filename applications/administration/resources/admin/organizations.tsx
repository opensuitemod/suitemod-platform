import { Button, Input } from "@suitemod/admin";
import { ArrowRight, Building2 } from "lucide-react";
import { useState } from "react";
import {
  root,
  toggle,
  type Context,
  type Member,
  type Organization,
  visible,
} from "./types";
import { Draft, hasChanges } from "./drafts";

function Settings({ ctx, org }: { ctx: Context; org?: Organization }) {
  const [dirty, mark] = useState(false);
  return (
    <form
      onChange={(e) => mark(hasChanges(e))}
      onSubmit={(e) => {
        e.preventDefault();
        const data = new FormData(e.currentTarget);
        if (
          org?.active &&
          !data.has("active") &&
          !confirm(
            "Disable access for all members of " +
              org.name +
              "? Memberships will be kept.",
          )
        )
          return;
        void ctx.save({
          kind: "organization",
          id: org?.id,
          name: data.get("name"),
          active: data.has("active"),
          export: data.has("export"),
        });
      }}
    >
      <div className="fields">
        <label htmlFor="org-name">
          Organization name
          <Input
            id="org-name"
            name="name"
            required
            minLength={2}
            maxLength={100}
            defaultValue={org?.name}
          />
        </label>
        <label className="toggle">
          <input
            name="active"
            type="checkbox"
            defaultChecked={org?.active ?? true}
          />
          Active
        </label>
        {ctx.model.fixtures && (
          <label className="toggle">
            <input name="export" type="checkbox" defaultChecked={org?.export} />
            Allow Staff exports for authorized members
          </label>
        )}
      </div>
      <div className="actions">
        <Draft changed={dirty} />
        <Button disabled={ctx.busy}>
          {org ? "Save organization" : "Create organization"}
        </Button>
      </div>
    </form>
  );
}
export function Organizations(ctx: Context) {
  const { model, record } = ctx;
  const [query, search] = useState("");
  const matches = (name: string) =>
    name.toLowerCase().includes(query.trim().toLowerCase());
  const org = model.organizations?.find((o) => o.id === record);
  const list = model.organizations?.filter((o) => matches(o.name));
  const detail = model.organization;
  if (!org || !detail)
    return (
      <>
        <div className="title">
          <h1>Organizations</h1>
        </div>
        <section className="box">
          <Input
            type="search"
            placeholder="Search organizations"
            aria-label="Search organizations"
            value={query}
            onChange={(e) => search(e.target.value)}
          />
          {list?.map((o) => (
            <a
              key={o.id}
              className="org-link"
              href={root + "organizations/" + o.id + "/view"}
            >
              <Building2 size={19} />
              <span>
                <b>{o.name}</b>
                <small>
                  {o.members} active{" "}
                  {o.members === 1 ? "membership" : "memberships"}
                </small>
              </span>
              <span className="badge">{o.active ? "Active" : "Inactive"}</span>
              <ArrowRight size={18} />
            </a>
          ))}
          {!list?.length && (
            <p>
              {query ? "No matching organizations." : "No organizations yet."}
            </p>
          )}
        </section>
        {model.authority.root && (
          <details className="box">
            <summary>New organization</summary>
            <Settings ctx={ctx} />
          </details>
        )}
      </>
    );
  const members = detail.members.filter((m) => matches(m.name));
  return (
    <>
      <div className="title">
        <h1>{org.name}</h1>
        <span className="badge">{org.active ? "Active" : "Inactive"}</span>
      </div>
      {model.authority.root && (
        <details className="box">
          <summary>Organization settings</summary>
          <Settings org={org} ctx={ctx} />
        </details>
      )}
      <section className="box">
        <h2>Members</h2>
        <Input
          aria-label="Search members"
          type="search"
          placeholder="Search members"
          value={query}
          onChange={(e) => search(e.target.value)}
        />
        {members.map((member) => (
          <details className="member" key={member.id}>
            <summary>
              {member.name}{" "}
              <span className="badge">
                {!member.eligible
                  ? "Ineligible"
                  : member.active
                    ? "Active"
                    : "Suspended"}
              </span>
            </summary>
            <Membership ctx={ctx} org={record} member={member} />
            {visible(model, "users") && (
              <a
                className="back-link"
                href={root + "users/" + member.id + "/access"}
              >
                Review all access
              </a>
            )}
          </details>
        ))}
        {!members.length && (
          <p>{query ? "No matching members." : "No members yet."}</p>
        )}
        {model.authority.root && (
          <p>
            To add a member, open their <a href={root + "users"}>user record</a>{" "}
            and select Access.
          </p>
        )}
      </section>
    </>
  );
}
export function Membership({
  ctx,
  org,
  member,
}: {
  ctx: Context;
  org: number;
  member: Member;
}) {
  const { model, busy, save } = ctx;
  const full = model.authority.root;
  const edit =
    !member.protected &&
    member.id !== model.actor &&
    (full || model.authority.organizations.includes(org));
  const [active, set] = useState(member.active);
  const [roles, assign] = useState(member.roles);
  const [direct, grant] = useState(member.direct);
  const [scoped, choose] = useState(member.scoped);
  const installed = new Set(model.apps.map((app) => app.id));
  const options =
    model.organization?.options.filter(
      (role) =>
        installed.has(role.application) || member.scoped.includes(role.id),
    ) ?? [];
  const dirty =
    active !== member.active ||
    JSON.stringify([roles, scoped, direct]) !==
      JSON.stringify([member.roles, member.scoped, member.direct]);
  return (
    <>
      <fieldset disabled={!edit}>
        <label className="toggle">
          <input
            type="checkbox"
            checked={active}
            onChange={() => set(!active)}
          />
          Active membership
        </label>
        {full && (
          <>
            {model.fixtures && (
              <>
                <h3>Staff directory</h3>
                <div className="choices">
                  {model.organization?.roles.map((r) => (
                    <label key={r}>
                      <input
                        type="checkbox"
                        checked={roles.includes(r)}
                        onChange={() => assign(toggle(roles, r))}
                      />
                      {r}
                    </label>
                  ))}
                  {["enter staff", "export staff", "manage staff exports"].map(
                    (p) => (
                      <label key={p}>
                        <input
                          type="checkbox"
                          checked={direct.includes(p)}
                          onChange={() => grant(toggle(direct, p))}
                        />
                        {p}
                      </label>
                    ),
                  )}
                </div>
              </>
            )}
            {!!options.length && (
              <>
                <h3>Roles in this organization only</h3>
                <div className="choices">
                  {options.map((r) => (
                    <label key={r.id}>
                      <input
                        type="checkbox"
                        checked={scoped.includes(r.id)}
                        onChange={() => choose(toggle(scoped, r.id))}
                      />
                      {r.name} · {r.application}
                      {!installed.has(r.application) && " (unavailable)"}
                    </label>
                  ))}
                </div>
              </>
            )}
          </>
        )}
      </fieldset>
      {edit ? (
        <div className="actions">
          <Draft changed={dirty} />
          <Button
            disabled={busy || !dirty}
            onClick={() =>
              save({
                kind: "membership",
                org,
                member: {
                  id: member.id,
                  active,
                  roles: full ? roles : [],
                  direct: full ? direct : [],
                  scoped: full ? scoped : [],
                },
              })
            }
          >
            Save membership
          </Button>
        </div>
      ) : (
        <p>Read-only membership</p>
      )}
    </>
  );
}
export function Memberships({
  model,
  save,
  busy,
}: {
  model: Context["model"];
  save: Context["save"];
  busy: boolean;
}) {
  const pending = model.organizations?.filter(
    (o) => !model.memberships?.some((m) => m.id === o.id),
  );
  const user = model.people[0];
  return (
    <section className="box">
      <h2>Organization access</h2>
      {model.memberships?.map((m) => (
        <div className="review scope" key={m.id}>
          <h3>
            <a href={root + "organizations/" + m.id + "/view"}>{m.name}</a>
          </h3>
          {model.fixtures && (
            <>
              <p className={m.reason ? "denied" : "permitted"}>
                Staff directory · {m.reason || "Can enter"}
              </p>
              <p className={m.exportReason ? "denied" : "permitted"}>
                CSV export · {m.exportReason || "Allowed"}
              </p>
              {Object.entries(m.roles).map(([role, keys]) => (
                <p key={role}>
                  {role} · {keys.join(", ")}
                </p>
              ))}
              {!!m.direct.length && (
                <p>Direct permissions · {m.direct.join(", ")}</p>
              )}
            </>
          )}
          {!model.fixtures && <p>{m.membership || "Active membership"}</p>}
          {m.decisions.map((a) => (
            <div key={a.name}>
              <h3>
                {a.name} · {a.reason || "Can enter"}
              </h3>
              {a.actions.map((k) => (
                <p key={k.key}>
                  {k.key} · {k.reason || "Allowed"}
                </p>
              ))}
            </div>
          ))}
          {m.scoped.length > 0 && <p>Scoped roles · {m.scoped.join(", ")}</p>}
        </div>
      ))}
      {!model.memberships?.length && <p>No memberships.</p>}
      {model.authority.root &&
        !model.restricted &&
        !model.protected &&
        !!pending?.length && (
          <form
            className="actions"
            onSubmit={(e) => {
              e.preventDefault();
              const org = Number(
                new FormData(e.currentTarget).get("organization"),
              );
              void save(
                {
                  kind: "membership",
                  org,
                  member: {
                    id: user.id,
                    active: true,
                    scoped: [],
                    direct: [],
                    roles: [],
                  },
                },
                root + "organizations/" + org + "/view",
              );
            }}
          >
            <select
              aria-label="Organization"
              name="organization"
              required
              defaultValue=""
            >
              <option value="">Select organization</option>
              {pending.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.name}
                </option>
              ))}
            </select>
            <Button disabled={busy}>Add membership</Button>
          </form>
        )}
    </section>
  );
}
