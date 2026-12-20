import { Draft, differences, hasChanges } from "./drafts";
import { useState } from "react";
import { Button, Input } from "@suitemod/admin";
import { assigned, visible, can, root, toggle, type Context } from "./types";
import { Access } from "./access";

function RecordTabs({
  link,
  action,
  editable,
  resource,
}: {
  link: string;
  action: string;
  editable: boolean;
  resource: "user" | "role";
}) {
  const tabs = [
    ["view", "Details"],
    ...(editable ? [["edit", "Edit " + resource]] : []),
    resource === "user" ? ["access", "Access"] : ["permissions", "Permissions"],
  ];
  return (
    <div className="tabs">
      {tabs.map(([id, label]) => (
        <a
          key={id}
          aria-current={action === id ? "page" : undefined}
          href={link + "/" + id}
        >
          {label}
        </a>
      ))}
    </div>
  );
}
export function UserEditor(ctx: Context) {
  const { model, record, save, busy, action } = ctx;
  const [changed, mark] = useState(false);
  const user = model.people.find((p) => p.id === record);
  const locked =
    !!user && (model.restricted || model.protected || !can(model, "profiles"));
  const [invite, setInvite] = useState(
    !model.fixtures || !model.authority.root,
  );
  const link = root + "users/" + record;
  if (!user && action !== "create") return null;
  return (
    <>
      <h1>
        {user
          ? (action === "access"
              ? "Access — "
              : action === "edit"
                ? "Edit "
                : "") + user.name
          : "New user"}
      </h1>
      {user && (
        <RecordTabs
          resource="user"
          action={action}
          link={link}
          editable={!locked}
        />
      )}
      {action === "view" && user ? (
        <>
          <section className="box">
            <h2>Profile</h2>
            <dl className="facts">
              <div>
                <dt>Email</dt>
                <dd>{user.email}</dd>
              </div>
              <div>
                <dt>Status</dt>
                <dd>{user.active ? "Active" : "Inactive"}</dd>
              </div>
            </dl>
            {model.invitation && (
              <div className="review">
                <h3>
                  Invitation ·{" "}
                  {model.invitation.expired ? "Expired" : "Pending"}
                </h3>
                <p>Delivery status · {model.invitation.state}</p>
                {model.invitation.resend ? (
                  <form
                    method="post"
                    action={root + "delivery/resend"}
                    onSubmit={(event) => {
                      if (
                        !confirm(
                          "Replace the invitation for " + user.name + "?",
                        )
                      )
                        event.preventDefault();
                    }}
                  >
                    <input type="hidden" name="_token" value={ctx.csrf} />
                    <input
                      type="hidden"
                      name="id"
                      value={model.invitation.id}
                    />
                    <input type="hidden" name="from_profile" value="yes" />
                    <Button variant="outline">Resend invitation</Button>
                  </form>
                ) : (
                  <p>
                    Wait one minute before sending another code. If delivery is
                    blocked, check{" "}
                    <a href={root + "delivery"}>Email delivery</a>.
                  </p>
                )}
              </div>
            )}
            {(model.protected || model.restricted) && (
              <p>Platform administrator accounts are protected.</p>
            )}
          </section>
          <section className="box">
            <h2>Access summary</h2>
            <dl className="facts">
              <div>
                <dt>Assigned roles</dt>
                <dd>
                  {user.roles.length
                    ? assigned(model, user).map((r) => (
                        <a
                          key={r.id}
                          href={
                            visible(model, "roles")
                              ? root + "roles/" + r.id + "/view"
                              : undefined
                          }
                        >
                          {r.name}
                        </a>
                      ))
                    : "None"}
                </dd>
              </div>
              <div>
                <dt>Direct permissions</dt>
                <dd>{user.direct.join(", ") || "None"}</dd>
              </div>
            </dl>
          </section>
          <a className="back-link" href={root + "users"}>
            Back to users
          </a>
        </>
      ) : action === "access" && user ? (
        <Access {...ctx} user={user} />
      ) : (
        <form
          onChange={(e) => mark(hasChanges(e))}
          onSubmit={(e) => {
            e.preventDefault();
            const data = new FormData(e.currentTarget);
            if (
              user?.active &&
              !data.has("active") &&
              !confirm(
                "Deactivate " +
                  user.name +
                  "? They will lose access. Their roles and history will be retained.",
              )
            )
              return;
            void save(
              {
                kind: "profile",
                id: user?.id,
                name: data.get("name"),
                email: data.get("email"),
                active: data.has("active"),
                password: data.get("password"),
              },
              root + "users",
            );
          }}
        >
          <section className="box">
            <h2>Profile</h2>
            <fieldset className="fields" disabled={locked}>
              <label htmlFor="details-name">
                Name
                <Input
                  id="details-name"
                  data-guide="name"
                  name="name"
                  required
                  minLength={2}
                  maxLength={100}
                  defaultValue={user?.name}
                />
              </label>
              <label htmlFor="details-email">
                Email
                <Input
                  id="details-email"
                  data-guide="email"
                  name="email"
                  type="email"
                  required
                  readOnly={!!user && !model.authority.root}
                  defaultValue={user?.email}
                />
              </label>
              {!user && model.fixtures && model.authority.root && (
                <label className="toggle">
                  <input
                    type="checkbox"
                    checked={invite}
                    onChange={() => setInvite(!invite)}
                  />
                  Invite by email
                </label>
              )}
              {!user && invite && (
                <p>
                  The recipient sets a password and connects an authenticator.
                  The invitation expires in 30 minutes.
                </p>
              )}
              {!user && !invite && (
                <label htmlFor="details-password">
                  Password
                  <Input
                    id="details-password"
                    name="password"
                    type="password"
                    required
                    autoComplete="new-password"
                    minLength={12}
                    maxLength={128}
                  />
                </label>
              )}
              <label className="toggle">
                <input
                  data-guide="active"
                  name="active"
                  required={!user && invite}
                  type="checkbox"
                  defaultChecked={user?.active ?? true}
                />
                Active
              </label>
            </fieldset>
            {(model.protected || model.restricted) && (
              <p>Platform administrator accounts are protected.</p>
            )}
          </section>
          <div className="actions">
            <Draft changed={changed} />
            {!locked && (
              <Button disabled={busy}>
                {user ? "Save changes" : "Create"}
              </Button>
            )}
            <a href={root + "users"}>{locked ? "Back to users" : "Cancel"}</a>
          </div>
        </form>
      )}
    </>
  );
}

export function RoleEditor({ model, record, save, action, busy }: Context) {
  const [changed, mark] = useState(false);
  const role = model.roles.find((r) => r.id === record);
  const [permissions, choose] = useState(role?.permissions ?? []);
  const count = differences(role?.permissions ?? [], permissions);
  const app = model.apps.find((a) => a.id === role?.application);
  const link = root + "roles/" + record;
  const applications = model.apps.filter(
    (a) => a.id !== "administration" || role?.standard,
  );
  if (!role && !applications.length)
    return (
      <>
        <h1>New role</h1>
        <p>Install an application before creating a custom role.</p>
        <a href={root + "roles"}>Back to roles</a>
      </>
    );
  return (
    <>
      <h1>
        {role
          ? (action === "permissions"
              ? "Permissions — "
              : action === "edit"
                ? "Edit "
                : "") + role.name
          : "New role"}
      </h1>
      {role && (
        <RecordTabs
          resource="role"
          link={link}
          action={action}
          editable={model.authority.root && !role.standard}
        />
      )}
      {action === "view" && role ? (
        <>
          <section className="box">
            <h2>Role details</h2>
            <dl className="facts">
              <div>
                <dt>Application</dt>
                <dd>{app?.label}</dd>
              </div>
              <div>
                <dt>Type</dt>
                <dd>{role.standard ? "Standard" : "Custom"}</dd>
              </div>
              <div>
                <dt>Assigned users</dt>
                <dd>{role.assigned}</dd>
              </div>
            </dl>
            {role.standard && (
              <p>This standard role is managed by {app?.label}.</p>
            )}
          </section>
          <section className="box">
            <h2>Granted permissions</h2>
            {role.permissions.length ? (
              <ul className="permission-list">
                {role.permissions.map((p) => (
                  <li key={p}>{p}</li>
                ))}
              </ul>
            ) : (
              <p>No permissions granted.</p>
            )}
          </section>
          <a className="back-link" href={root + "roles"}>
            Back to roles
          </a>
        </>
      ) : (
        <form
          onChange={(e) => mark(hasChanges(e))}
          onSubmit={(e) => {
            e.preventDefault();
            const data = new FormData(e.currentTarget);
            if (action === "permissions")
              void save({ kind: "permissions", id: record, permissions });
            else
              void save(
                {
                  kind: "role",
                  id: role?.id,
                  name: data.get("name"),
                  application: role?.application ?? data.get("application"),
                },
                root + "roles",
              );
          }}
        >
          <section className="box">
            {role?.standard && (
              <p>This standard role is managed by {app?.label}.</p>
            )}
            {action === "permissions" ? (
              <>
                <h2>{app?.label}</h2>
                <div className="choices">
                  {app?.permissions.map((p) => (
                    <label key={p}>
                      <input
                        type="checkbox"
                        disabled={!model.authority.root || role?.standard}
                        checked={permissions.includes(p)}
                        onChange={() => choose(toggle(permissions, p))}
                      />
                      {p}
                    </label>
                  ))}
                </div>
              </>
            ) : (
              <div className="fields">
                <label htmlFor="role-name">
                  Name
                  <Input
                    id="role-name"
                    name="name"
                    required
                    minLength={3}
                    defaultValue={role?.name}
                    disabled={!model.authority.root || role?.standard}
                  />
                </label>
                <label>
                  Application
                  <select
                    name="application"
                    disabled={!!role}
                    defaultValue={role?.application ?? applications[0]?.id}
                  >
                    {applications.map((a) => (
                      <option value={a.id} key={a.id}>
                        {a.label}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
            )}
          </section>
          <div className="actions">
            {action === "permissions" ? (
              <Draft changed={count > 0}>
                {count} permission changes · {role?.assigned} assigned users
              </Draft>
            ) : (
              <Draft changed={changed} />
            )}
            {model.authority.root && !role?.standard && (
              <Button disabled={busy}>
                {role ? "Save changes" : "Create"}
              </Button>
            )}
            <a href={root + "roles"}>
              {role?.standard ? "Back to roles" : "Cancel"}
            </a>
            {model.authority.root &&
              role &&
              !role.standard &&
              role.assigned === 0 && (
                <Button
                  type="button"
                  variant="destructive"
                  disabled={busy}
                  onClick={() => {
                    if (
                      confirm(
                        "Delete the unused role “" +
                          role.name +
                          "”? This cannot be undone.",
                      )
                    )
                      void save(
                        { kind: "delete_role", id: record },
                        root + "roles",
                      );
                  }}
                >
                  Delete role
                </Button>
              )}
          </div>
        </form>
      )}
    </>
  );
}
