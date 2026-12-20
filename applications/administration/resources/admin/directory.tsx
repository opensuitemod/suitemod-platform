import { useState, useEffect, useRef } from "react";
import {
  DataTable,
  dismissible,
  Button,
  Input,
  type Column,
  type PageState,
} from "@suitemod/admin";
import { Search, Settings2, Rows3, AlignJustify, X } from "lucide-react";
import { root, type Context } from "./types";

type View = PageState & {
  filter: string;
  query: string;
  hidden: string[];
  compact: boolean;
};
type Saved = { name: string; view: View };
const initial: View = {
  filter: "",
  query: "",
  hidden: [],
  compact: false,
  page: 0,
  sort: "",
  descending: false,
};

function load<T>(storage: Storage, key: string, fallback: T): T {
  try {
    return JSON.parse(storage.getItem(key) ?? "null") ?? fallback;
  } catch {
    return fallback;
  }
}
export function clearDirectorySessions() {
  for (const key of Object.keys(sessionStorage))
    if (key.startsWith("administration.list.")) sessionStorage.removeItem(key);
}
export function Directory<T extends { id: number }>({
  resource,
  columns,
  ctx,
}: {
  resource: "users" | "roles";
  columns: Column<T>[];
  ctx: Context;
}) {
  const isPeople = resource === "users";
  const label = isPeople ? "Users" : "Roles";
  const key = "administration.list." + ctx.model.actor + "." + resource;
  const [view, set] = useState<View>(() =>
    load(sessionStorage, key, {
      ...initial,
      ...load(localStorage, key + ".display", {}),
    }),
  );
  const [views, list] = useState<Saved[]>(() =>
    load(localStorage, key + ".views", []),
  );
  const [name, rename] = useState("");
  const [problem, warn] = useState("");
  const [retry, refresh] = useState(0);
  const panel = useRef<HTMLDetailsElement>(null);
  const [result, receive] = useState<{
    request: string;
    rows: T[];
    total: number;
    error?: boolean;
  }>();
  function store(storage: Storage, id: string, value: unknown) {
    try {
      storage.setItem(id, JSON.stringify(value));
    } catch {
      warn("Browser storage unavailable. Changes will only last on this page.");
    }
  }
  function change(update: Partial<View>) {
    const next = { ...view, ...update };
    set(next);
    store(sessionStorage, key, next);
    if ("hidden" in update || "compact" in update)
      store(localStorage, key + ".display", {
        hidden: next.hidden,
        compact: next.compact,
      });
  }
  function saveViews(next: Saved[]) {
    list(next);
    store(localStorage, key + ".views", next);
  }
  const { filter, query, page, sort, descending } = view;
  const request = JSON.stringify({
    filter: { resource, filter, query, page, sort, descending },
  });
  useEffect(() => {
    const controller = new AbortController();
    const timer = setTimeout(
      async () => {
        try {
          const response = await fetch(root + "directory", {
            method: "POST",
            body: request,
            redirect: "error",
            headers: {
              "Content-Type": "application/json",
              Accept: "application/json",
              "X-CSRF-TOKEN": ctx.csrf,
            },
            signal: controller.signal,
          });
          if (!response.ok) throw Error();
          const data = await response.json();
          if (controller.signal.aborted) return;
          if (page > 0 && page * 10 >= data.total) {
            const last = Math.max(0, Math.ceil(data.total / 10) - 1);
            set((old) => ({ ...old, page: last }));
            return;
          }
          receive({ ...data, request });
        } catch {
          if (!controller.signal.aborted)
            receive({ request, rows: [], total: 0, error: true });
        }
      },
      query ? 160 : 0,
    );
    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [ctx.csrf, request, retry, page, query]);
  useEffect(() => dismissible(panel.current), []);
  const options = columns.filter(
    (c) => c.id && c.id !== "actions" && c.id !== "name",
  );
  const loading = result?.request !== request;
  return (
    <section
      className={"directory " + resource + (view.compact ? " dense" : "")}
    >
      <div className="toolbar">
        <label className="search-field" htmlFor="resource-search">
          <Search size={17} />
          <Input
            id="resource-search"
            data-guide="directory-search"
            type="search"
            value={query}
            maxLength={150}
            placeholder="Search"
            aria-label={"Search " + label}
            onChange={(e) => change({ query: e.target.value, page: 0 })}
          />
        </label>
        <select
          value={filter}
          aria-label={isPeople ? "Filter by status" : "Filter by type"}
          onChange={(e) => change({ filter: e.target.value, page: 0 })}
        >
          <option value="">{isPeople ? "All statuses" : "All types"}</option>
          {(isPeople ? ["Active", "Inactive"] : ["Standard", "Custom"]).map(
            (o) => (
              <option key={o} value={o.toLowerCase()}>
                {o}
              </option>
            ),
          )}
        </select>
        <Button
          className="density"
          variant="ghost"
          aria-label={view.compact ? "Comfortable rows" : "Compact rows"}
          onClick={() => change({ compact: !view.compact })}
        >
          {view.compact ? <Rows3 /> : <AlignJustify />}
          <span>{view.compact ? "Comfortable rows" : "Compact rows"}</span>
        </Button>
        <details className="view-options" ref={panel}>
          <summary aria-label="View table settings" title="Table settings">
            <Settings2 size={17} />
            <span>View</span>
          </summary>
          <div>
            <label className="sort-control">
              Sort by
              <select
                value={sort ? sort + (descending ? "-desc" : "-asc") : ""}
                onChange={(e) => {
                  const [field, direction] = e.target.value.split("-");
                  change({
                    sort: field,
                    descending: direction === "desc",
                    page: 0,
                  });
                }}
              >
                <option value="">Original order</option>
                {columns
                  .filter(
                    (c) =>
                      c.id &&
                      !view.hidden.includes(c.id) &&
                      ("accessorKey" in c || "accessorFn" in c),
                  )
                  .flatMap((c) =>
                    ["asc", "desc"].map((order) => (
                      <option key={c.id + order} value={c.id + "-" + order}>
                        {String(c.header)}{" "}
                        {order === "asc" ? "ascending" : "descending"}
                      </option>
                    )),
                  )}
              </select>
            </label>
            <strong>Columns</strong>
            {options.map((c) => (
              <label key={c.id}>
                <input
                  type="checkbox"
                  checked={!view.hidden.includes(c.id!)}
                  onChange={(e) =>
                    change({
                      hidden: e.target.checked
                        ? view.hidden.filter((id) => id !== c.id)
                        : [...view.hidden, c.id!],
                      ...(sort === c.id
                        ? { sort: "", descending: false, page: 0 }
                        : {}),
                    })
                  }
                />
                {String(c.header)}
              </label>
            ))}
            <strong>Saved views</strong>
            {views.map((s, i) => (
              <div key={s.name} className="saved-option">
                <button
                  onClick={() => {
                    change(s.view);
                    panel.current!.open = false;
                    panel.current!.querySelector("summary")?.focus();
                  }}
                >
                  {s.name}
                </button>
                <button
                  aria-label={"Remove " + s.name}
                  onClick={() => saveViews(views.filter((_, j) => i !== j))}
                >
                  <X size={15} />
                </button>
              </div>
            ))}
            <p>
              Save filters, sort and layout on this device. Search text stays in
              this tab.
            </p>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (!name.trim()) return;
                saveViews([
                  ...views.filter((s) => s.name !== name.trim()),
                  { name: name.trim(), view: { ...view, query: "", page: 0 } },
                ]);
                rename("");
              }}
            >
              <Input
                aria-label="View name"
                placeholder="View name"
                value={name}
                maxLength={36}
                onChange={(e) => rename(e.target.value)}
              />
              <Button disabled={!name.trim()} size="sm">
                Save view
              </Button>
            </form>
            <button onClick={() => change(initial)}>Reset view</button>
          </div>
        </details>
      </div>
      {problem && <p role="alert">{problem}</p>}
      {!result ? (
        <p className="list-state" aria-live="polite">
          Loading {resource}…
        </p>
      ) : !loading && result.error ? (
        <div role="alert" className="list-state">
          Unable to load {resource}.{" "}
          <Button onClick={() => refresh(retry + 1)}>Retry</Button>
          <Button variant="ghost" onClick={() => change(initial)}>
            Reset view
          </Button>
        </div>
      ) : (
        <DataTable
          label={label}
          rows={loading ? [] : result.rows}
          columns={columns.filter((c) => !view.hidden.includes(c.id!))}
          rowKey={(r) => String(r.id)}
          empty={
            loading ? (
              "Loading " + resource + "…"
            ) : (
              <>
                No matching {resource}.{" "}
                <Button
                  variant="ghost"
                  onClick={() => change({ query: "", filter: "", page: 0 })}
                >
                  Clear filters
                </Button>
              </>
            )
          }
          server={{ state: view, total: result.total, onChange: change }}
        />
      )}
    </section>
  );
}
