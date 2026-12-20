import { Inbox } from "./notifications";
import { adminHelp } from "@suitemod/admin/guidance";
import { useState, useEffect, lazy, Suspense } from "react";
import {
  AdminShell,
  Toast,
  dismissible,
  compose,
  resourceDestinations,
  Button,
  ApplicationSwitcher,
  PageFinder,
  type Destination,
} from "@suitemod/admin";
import {
  ChevronRight,
  LogOut,
  UsersRound,
  ShieldCheck,
  Contact,
  PackageOpen,
} from "lucide-react";
import { clearDirectorySessions } from "./directory";
import { platform, Staff } from "./resources";
import { applyColor } from "./settings";
import { root, visible, type Model } from "./types";

const Lending = lazy(() => import("./lending"));
const resources = compose([platform]);

function Brand() {
  return (
    <a className="wordmark" href={root + "home"}>
      <svg width="26" height="26" viewBox="0 0 64 64" aria-hidden="true">
        <g fill="currentColor">
          <rect
            x="3"
            y="3"
            width="22"
            height="22"
            rx="3"
            fill="none"
            stroke="currentColor"
            strokeWidth="6"
          />
          <rect y="36" width="28" height="28" rx="6" />
          <rect x="36" y="36" width="28" height="28" rx="6" />
          <rect
            x="39"
            y="3"
            width="22"
            height="22"
            rx="3"
            fill="none"
            stroke="currentColor"
            strokeWidth="6"
          />
        </g>
      </svg>
      <b>suitemod</b>
    </a>
  );
}
function guard(event: BeforeUnloadEvent) {
  if (document.querySelector("main [data-unsaved]")) {
    event.preventDefault();
    event.returnValue = true;
  }
}

export default function Administration({
  model,
  csrf,
}: {
  model: Model;
  csrf: string;
}) {
  const [busy, pending] = useState(false);
  const [error, fail] = useState("");
  const [notice, message] = useState(() =>
    sessionStorage.getItem("platform.notice"),
  );
  const workspace = model.lending ?? model.staff;
  const current = model.lending
    ? "lending"
    : model.staff
      ? "staff"
      : "administration";
  const [section, part, sub] = workspace
    ? [current]
    : location.pathname.slice(root.length).split("/");
  const id = section === "delivery" ? "troubleshooting" : section;
  useEffect(() => {
    window.addEventListener("beforeunload", guard);
    return () => window.removeEventListener("beforeunload", guard);
  }, []);
  const apps = model.destinations.map((d) => ({
    ...d,
    href: workspace && d.id === current ? location.pathname : d.href,
    icon:
      d.id === "lending" ? (
        <PackageOpen size={18} />
      ) : d.id === "staff" ? (
        <UsersRound size={18} />
      ) : (
        <ShieldCheck size={18} />
      ),
  }));

  const app = apps.find((a) => a.id === current)!;
  const action = sub ?? part ?? "";
  const pages = new Map(
    [...resources].filter(
      ([key]) => visible(model, key) && key !== "profile" && key !== "security",
    ),
  );
  const page = resources.get(id);
  const help = adminHelp({
    locale: navigator.language.split("-")[0] === "es" ? "es" : "en",
    context: action ? id + "/" + action : section,
    scope: workspace
      ? JSON.stringify([current, workspace.org, model.actor])
      : "administration:" + model.actor,
    endpoint: root + "guidance",
    helpUrl: root + "help",
    updatesUrl: root + "whats-new",
  });
  const destinations: Destination[] = [
    ...resourceDestinations(
      new Map([...resources].filter(([key]) => visible(model, key))),
    ),
    ...(visible(model, "troubleshooting")
      ? [
          { id: "delivery", label: "Email delivery", href: root + "delivery" },
          {
            id: "failed-jobs",
            label: "Failed jobs",
            href: root + "troubleshooting?tab=jobs",
          },
        ]
      : []),
    ...help.destinations,
    ...apps.filter((a) => a.id !== "administration"),
  ];
  const workspacePages = new Map([
    [
      current,
      {
        id: current,
        label: model.lending ? "Equipment" : "Directory",
        href: location.pathname,
        icon: model.lending ? <PackageOpen /> : <Contact />,
        render: () => null,
      },
    ],
  ]);

  const title = model.lending
    ? "Equipment"
    : model.staff
      ? "Directory"
      : (page?.label ?? (id === "help" ? "Help center" : "What’s new"));
  const actor = model.actorName;
  useEffect(() => {
    document.title = title + " · Suitemod " + app.label;
    sessionStorage.removeItem("platform.notice");
    applyColor(localStorage.getItem("suitemod.preview") ?? model.color);
  }, [model, title, app.label]);
  useEffect(() => {
    if (!notice) return;
    function clearNotice(event: Event) {
      if (event.target instanceof Element && event.target.closest("main"))
        message("");
    }
    document.addEventListener("input", clearNotice);
    return () => document.removeEventListener("input", clearNotice);
  }, [notice]);
  function notify(text: string, error = false) {
    fail(error ? text : "");
    message(error ? "" : text);
  }
  async function save(
    data: Record<string, unknown>,
    destination = location.pathname,
  ) {
    if (busy) return;
    message("");
    pending(true);
    fail("");
    try {
      const response = await fetch(root + "change", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Accept: "application/json",
          "X-CSRF-TOKEN": csrf,
        },
        redirect: "error",
        body: JSON.stringify({ change: { ...data, revision: model.revision } }),
      });
      if (!response.ok) {
        const errors: Record<number, string> = {
          403: "You cannot change this record.",
          409: "Another change was saved or a name is already in use. Refresh and try again.",
          422: "Check the values, permissions and module dependencies.",
        };
        throw new Error(
          errors[response.status] ??
            "Could not save. Refresh the page to try again.",
        );
      }
      if (data.kind === "appearance")
        localStorage.removeItem("suitemod.preview");
      window.removeEventListener("beforeunload", guard);
      if ((data.kind === "profile" || data.kind === "role") && !data.id)
        sessionStorage.removeItem(
          "administration.list." +
            model.actor +
            "." +
            (data.kind === "role" ? "roles" : "users"),
        );
      sessionStorage.setItem("platform.notice", "Changes saved");
      location.assign(destination);
    } catch (e) {
      fail(e instanceof Error ? e.message : "Unable to save.");
      pending(false);
    }
  }
  return (
    <AdminShell
      label={app.label}
      switcher={<ApplicationSwitcher items={apps} current={current} />}
      breadcrumb={
        <div className="crumb">
          <span>{app.label}</span>
          <ChevronRight size={14} />
          {action ? (
            <>
              <a href={root + id}>{title}</a>
              <ChevronRight size={14} />
              {action === "view"
                ? "Details"
                : action[0].toUpperCase() + action.slice(1)}
            </>
          ) : (
            <span>{title}</span>
          )}
        </div>
      }
      brand={<Brand />}
      resources={workspace ? workspacePages : pages}
      current={id}
      tools={
        <>
          <PageFinder pages={destinations} />
          <Inbox csrf={csrf} initial={model.unread} />
          {help.toolbar}
        </>
      }
      account={
        <details className="account" ref={dismissible}>
          <summary>
            <span className="sr-only">Account </span>
            {actor
              .split(" ")
              .map((p) => p[0])
              .slice(0, 2)
              .join("")}
          </summary>
          <div>
            <strong>{actor}</strong>
            <a href={root + "profile"}>My profile</a>
            <a href={root + "security"}>Security &amp; sessions</a>
            {help.links}
            <form
              action={root + "logout"}
              method="post"
              onSubmit={clearDirectorySessions}
            >
              <input type="hidden" name="_token" value={csrf} />
              <Button variant="ghost">
                <LogOut />
                Sign out
              </Button>
            </form>
          </div>
        </details>
      }
    >
      {model.release && (
        <a className="sm-release" href={root + "whats-new#" + model.release.id}>
          New in {model.release.module} · {model.release.title} →
        </a>
      )}
      {(notice || error) && (
        <Toast
          tone={error ? "error" : "success"}
          message={error || notice || ""}
          onDismiss={() => {
            fail("");
            message("");
          }}
        />
      )}
      {model.lending ? (
        <Suspense fallback={<output>Loading equipment…</output>}>
          <Lending data={model.lending} csrf={csrf} />
        </Suspense>
      ) : model.staff ? (
        <Staff data={model.staff} />
      ) : page ? (
        page.render({
          csrf,
          notify,
          model,
          record: Number(part),
          action,
          busy,
          save,
        })
      ) : id === "whats-new" ? (
        help.updates
      ) : (
        help.center
      )}
    </AdminShell>
  );
}
