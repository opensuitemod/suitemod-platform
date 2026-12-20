import { Authentication } from "./identity";
import { Troubleshooting } from "./troubleshooting";
import { Wrench, Shield } from "lucide-react";
import { useState } from "react";
import {
  Button,
  DataTable,
  RowActions,
  type RowAction,
  Input,
  type AdminModule,
  type Column,
} from "@suitemod/admin";
import {
  UsersRound,
  Building2,
  History,
  Fingerprint,
  UserRound,
  Home,
  KeyRound,
  ShieldCheck,
  LayoutGrid,
  Paintbrush,
  CircleCheck,
  CircleMinus,
  Copy,
  Link2,
  UserRoundCheck,
  UserRoundX,
  Trash2,
  Plus,
  Download,
  ArrowRight,
} from "lucide-react";
import { Organizations } from "./organizations";
import { Activity, Account } from "./account";
import { can, visible, root, type Context, type Model } from "./types";
import { Directory } from "./directory";
import { UserEditor, RoleEditor } from "./details";
import { Applications, Appearance } from "./settings";

type RecordRow = { id: number; name: string; editable: boolean };
type UserRow = RecordRow & {
  email: string;
  roles: string[];
  active: boolean;
};
type RoleRow = RecordRow & {
  application: string;
  assigned: number;
  permissions: number;
  standard: boolean;
};
function recordName<T extends RecordRow>(resource: string): Column<T> {
  return {
    id: "name",
    header: "Name",
    accessorKey: "name",
    cell: ({ row }) => (
      <a
        className="record-name"
        href={root + resource + "/" + row.original.id + "/view"}
      >
        {row.original.name}
      </a>
    ),
  };
}
async function copy(ctx: Context, value: string, success: string) {
  try {
    await navigator.clipboard.writeText(value);
    ctx.notify(success);
  } catch {
    ctx.notify(
      "Clipboard unavailable. Open the record to copy the value manually.",
      true,
    );
  }
}
function actions<T extends RecordRow>(
  ctx: Context,
  resource: "users" | "roles",
  path: string,
  label: string,
  secondary: (row: T, link: string) => RowAction[],
): Column<T> {
  return {
    id: "actions",
    header: () => <span className="action-heading">Actions</span>,
    cell: ({ row: { original: item } }) => {
      const link = root + resource + "/" + item.id;
      return (
        <RowActions
          name={item.name}
          primary={{
            label,
            href: link + "/" + path,
            icon:
              resource === "users" ? (
                <ShieldCheck size={16} />
              ) : (
                <KeyRound size={16} />
              ),
          }}
          editHref={item.editable ? link + "/edit" : undefined}
          more={secondary(item, link)}
          busy={ctx.busy}
        />
      );
    },
  };
}
function People(ctx: Context) {
  if (ctx.action) return <UserEditor {...ctx} />;
  const columns: Column<UserRow>[] = [
    recordName("users"),
    { id: "email", header: "Email", accessorKey: "email" },
    {
      id: "roles",
      header: "Roles",
      cell: ({ row }) => (
        <div className="tags">
          {row.original.roles.map((r) => (
            <span className="badge" key={r}>
              {r}
            </span>
          ))}
        </div>
      ),
    },
    {
      id: "active",
      header: "Status",
      accessorKey: "active",
      cell: ({ row }) =>
        row.original.active ? (
          <span className="state enabled">
            <CircleCheck size={16} />
            Active
          </span>
        ) : (
          <span className="state">
            <CircleMinus size={16} />
            Inactive
          </span>
        ),
    },
    actions<UserRow>(ctx, "users", "access", "Review access", (user) => {
      const items: RowAction[] = [
        {
          label: "Copy email",
          icon: <Copy size={16} />,
          onSelect: () => void copy(ctx, user.email, "Email copied"),
        },
      ];
      if (user.editable) {
        const verb = user.active ? "Deactivate" : "Reactivate";
        items.push({
          label: verb + " account",
          icon: user.active ? (
            <UserRoundX size={16} />
          ) : (
            <UserRoundCheck size={16} />
          ),
          destructive: user.active,
          onSelect: () => {
            if (
              confirm(
                verb +
                  " " +
                  user.name +
                  " (" +
                  user.email +
                  ")? " +
                  (user.active
                    ? "They will lose access. Their roles and history will be retained."
                    : "They will regain access under their assigned roles and permissions."),
              )
            )
              void ctx.save({
                kind: "set_active",
                id: user.id,
                active: !user.active,
              });
          },
        });
      }
      return items;
    }),
  ];
  return (
    <>
      <div className="title">
        <h1>Users</h1>
        {can(ctx.model, "profiles") && (
          <Button asChild>
            <a data-guide="new-user" href={root + "users/create"}>
              <Plus />
              New user
            </a>
          </Button>
        )}
      </div>
      <Directory resource="users" ctx={ctx} columns={columns} />
    </>
  );
}
function Roles(ctx: Context) {
  if (ctx.action) return <RoleEditor {...ctx} />;
  const columns: Column<RoleRow>[] = [
    recordName("roles"),
    {
      id: "application",
      header: "Application",
      accessorFn: (r) =>
        ctx.model.apps.find((a) => a.id === r.application)?.label,
    },
    {
      id: "standard",
      header: "Type",
      accessorKey: "standard",
      cell: ({ row }) => (
        <span className="badge">
          {row.original.standard ? "Standard" : "Custom"}
        </span>
      ),
    },
    { id: "permissions", header: "Permissions", accessorKey: "permissions" },
    { id: "assigned", header: "Assigned users", accessorKey: "assigned" },
    actions<RoleRow>(
      ctx,
      "roles",
      "permissions",
      "Permissions",
      (role, link) => {
        const items: RowAction[] = [
          {
            label: "Copy role link",
            icon: <Link2 size={16} />,
            onSelect: () =>
              void copy(
                ctx,
                location.origin + link + "/view",
                "Role link copied",
              ),
          },
        ];
        if (role.editable && role.assigned === 0)
          items.push({
            label: "Delete role",
            icon: <Trash2 size={16} />,
            destructive: true,
            onSelect: () => {
              if (
                confirm(
                  "Delete the unused role “" +
                    role.name +
                    "”? This cannot be undone.",
                )
              )
                void ctx.save({ kind: "delete_role", id: role.id });
            },
          });
        return items;
      },
    ),
  ];
  return (
    <>
      <div className="title">
        <h1>Roles</h1>
        {ctx.model.authority.root && ctx.model.apps.length > 1 && (
          <Button asChild>
            <a href={root + "roles/create"}>
              <Plus />
              New role
            </a>
          </Button>
        )}
      </div>
      <Directory resource="roles" ctx={ctx} columns={columns} />
    </>
  );
}
function Welcome({ model }: Context) {
  const lending = model.destinations.find((d) => d.id === "lending");
  const configuration = [
    "organizations",
    "users",
    "roles",
    "applications",
  ].some((key) => visible(model, key));
  return (
    <>
      <div className="title">
        <h1>Administration</h1>
        {can(model, "profiles") && (
          <Button asChild>
            <a data-guide="new-user" href={root + "users/create"}>
              <Plus />
              New user
            </a>
          </Button>
        )}
      </div>
      <div className="overview">
        <section className="box">
          {!can(model, "review") ? (
            <>
              <h2>My account</h2>
              <a href={root + "profile"}>
                My profile <ArrowRight />
              </a>
              <a href={root + "security"}>
                Security &amp; sessions <ArrowRight />
              </a>
            </>
          ) : (
            <>
              <h2>Recent changes</h2>
              {model.history.length === 0 ? (
                <p>
                  Saved changes to accounts, roles and applications will appear
                  here.
                </p>
              ) : (
                <ol>
                  {model.history.map((entry, i) => (
                    <li key={i}>
                      <div>
                        <b>{entry.action}</b>
                        {entry.subject && (
                          <>
                            {" "}
                            ·{" "}
                            <a
                              href={
                                root + "users/" + entry.subject_id + "/access"
                              }
                            >
                              {entry.subject}
                            </a>
                          </>
                        )}
                      </div>
                      <span>
                        {entry.actor} · {entry.occurred} UTC
                      </span>
                    </li>
                  ))}
                </ol>
              )}
            </>
          )}
        </section>
        <section className="box">
          <h2>{configuration ? "Access and configuration" : "My workspace"}</h2>
          {lending && (
            <a href={lending.href}>
              Equipment lending <ArrowRight />
            </a>
          )}
          {!configuration && model.personalLoans && (
            <a href={root + "profile#loans"}>
              My equipment <ArrowRight />
            </a>
          )}
          {!configuration && !model.personalLoans && (
            <a href={root + "help"}>
              Help center <ArrowRight />
            </a>
          )}
          {visible(model, "organizations") && (
            <a href={root + "organizations"}>
              Review memberships <ArrowRight />
            </a>
          )}
          {visible(model, "users") && (
            <a data-guide="review-directory" href={root + "users"}>
              Review user access <ArrowRight />
            </a>
          )}
          {visible(model, "roles") && (
            <a href={root + "roles"}>
              Manage role permissions <ArrowRight />
            </a>
          )}
          {visible(model, "applications") && (
            <a href={root + "applications"}>
              Configure modules <ArrowRight />
            </a>
          )}
        </section>
      </div>
    </>
  );
}
export function Staff({ data }: { data: NonNullable<Model["staff"]> }) {
  const [search, find] = useState("");
  const rows = data.rows.filter((r) =>
    [r.name, r.team, r.job_title]
      .join(" ")
      .toLowerCase()
      .includes(search.trim().toLowerCase()),
  );
  return (
    <>
      <div className="title">
        <h1>Staff directory</h1>
        {data.export && (
          <Button asChild>
            <a download href={"/staff/" + data.org + "/directory.csv"}>
              <Download />
              Export CSV
            </a>
          </Button>
        )}
      </div>
      <div className="orgs">
        <label>
          Organization{" "}
          <select
            value={data.org}
            onChange={(e) => location.assign("/staff/" + e.target.value)}
          >
            {data.organizations.map((o) => (
              <option value={o.id} key={o.id}>
                {o.name}
              </option>
            ))}
          </select>
        </label>
        {data.export ? (
          <p>CSV includes all staff in this organization.</p>
        ) : (
          <p>Exports are unavailable for this organization.</p>
        )}
      </div>
      <section className="directory">
        <div className="toolbar">
          <Input
            type="search"
            placeholder="Search staff"
            aria-label="Search staff"
            value={search}
            onChange={(e) => find(e.target.value)}
          />
        </div>
        <DataTable
          label="Staff"
          rows={rows}
          columns={[
            { header: "Name", accessorKey: "name" },
            { header: "Team", accessorKey: "team" },
            { header: "Job title", accessorKey: "job_title" },
          ]}
          rowKey={(r) => r.id.toString()}
          empty="No matching staff."
        />
      </section>
    </>
  );
}
export const platform: AdminModule<Context> = {
  id: "platform",
  resources: [
    {
      id: "home",
      label: "Home",
      href: root + "home",
      icon: <Home />,
      render: (ctx) => <Welcome {...ctx} />,
    },
    {
      id: "users",
      label: "Users",
      href: root + "users",
      icon: <UsersRound />,
      render: (ctx) => <People {...ctx} />,
    },
    {
      id: "organizations",
      label: "Organizations",
      href: root + "organizations",
      icon: <Building2 />,
      render: (ctx) => <Organizations {...ctx} />,
    },
    {
      id: "roles",
      label: "Roles & permissions",
      href: root + "roles",
      icon: <KeyRound />,
      render: (ctx) => <Roles {...ctx} />,
    },
    {
      id: "applications",
      label: "Applications",
      href: root + "applications",
      icon: <LayoutGrid />,
      render: (ctx) => <Applications {...ctx} />,
    },
    {
      id: "appearance",
      label: "Appearance",
      href: root + "appearance",
      icon: <Paintbrush />,
      render: (ctx) => <Appearance {...ctx} />,
    },
    {
      id: "authentication",
      label: "Authentication",
      href: root + "authentication",
      icon: <Shield />,
      render: (ctx) => <Authentication {...ctx} />,
    },
    {
      id: "troubleshooting",
      label: "Troubleshooting",
      href: root + "troubleshooting",
      icon: <Wrench />,
      render: (ctx) => <Troubleshooting {...ctx} />,
    },
    {
      id: "activity",
      label: "Activity history",
      href: root + "activity",
      icon: <History />,
      render: (ctx) => <Activity {...ctx} />,
    },
    {
      id: "profile",
      label: "My profile",
      href: root + "profile",
      icon: <UserRound />,
      render: (ctx) => <Account {...ctx} />,
    },
    {
      id: "security",
      label: "Security & sessions",
      href: root + "security",
      icon: <Fingerprint />,
      render: (ctx) => <Account {...ctx} security />,
    },
  ],
};
