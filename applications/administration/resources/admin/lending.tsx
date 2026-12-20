import {
  useState,
  useRef,
  useLayoutEffect,
  useMemo,
  type FormEvent,
} from "react";
import { Button, Input, DataTable, type Column } from "@suitemod/admin";
import { Plus, Search, Clock3, CircleCheck, CircleAlert } from "lucide-react";
import "./lending.css";

type Asset = {
  id: number;
  revision: number;
  name: string;
  tag: string;
  borrower: string | null;
  due: string | null;
  overdue: boolean;
  renewed: boolean;
};
type Choice = { id: number; name: string };
type Action = "issue" | "renew" | "return";
export type Inventory = {
  org: number;
  organizations: Choice[];
  borrowers: Choice[];
  allowed: Record<Action | "add", boolean>;
  rows: Asset[];
};
type Operation = { kind: "add" } | { kind: Action; row: Asset };
const labels = {
  add: "Add equipment",
  issue: "Check out",
  renew: "Renew",
  return: "Return",
};
const notices = {
  add: "Equipment added",
  issue: "Equipment checked out",
  renew: "Loan extended by seven days",
  return: "Return recorded",
};
const dateFormat = new Intl.DateTimeFormat("en", {
  month: "short",
  day: "numeric",
  year: "numeric",
  timeZone: "UTC",
});
function date(value: string) {
  return dateFormat.format(new Date(value));
}
function Status({ row }: { row: Asset }) {
  const Icon = row.overdue ? CircleAlert : row.due ? Clock3 : CircleCheck;
  return (
    <span
      className={
        "loan-status " + (row.overdue ? "late" : row.due ? "out" : "available")
      }
    >
      <Icon size={16} />
      {row.overdue ? "Overdue" : row.due ? "On loan" : "Available"}
    </span>
  );
}
const filters = ["All", "Available", "On loan", "Overdue"] as const;
type Filter = (typeof filters)[number];
function matches(r: Asset, f: Filter) {
  switch (f) {
    case "All":
      return true;
    case "Available":
      return !r.due;
    case "On loan":
      return !!r.due;
    case "Overdue":
      return r.overdue;
  }
}
export default function Lending({
  data,
  csrf,
}: {
  data: Inventory;
  csrf: string;
}) {
  const [filter, select] = useState<Filter>("All");
  const [query, search] = useState("");
  const [operation, open] = useState<Operation | null>(null);
  const rows = useMemo(
    () =>
      data.rows.filter(
        (r) =>
          matches(r, filter) &&
          [r.tag, r.name, r.borrower]
            .join(" ")
            .toLowerCase()
            .includes(query.toLowerCase().trim()),
      ),
    [data.rows, filter, query],
  );
  const { allowed } = data;
  // Stable cell components keep the trigger mounted while the dialog is open.
  const columns = useMemo<Column<Asset>[]>(() => {
    function actions(row: Asset) {
      const options: Action[] = row.due ? ["renew", "return"] : ["issue"];
      return (
        <div className="loan-actions">
          {options.map(
            (kind) =>
              allowed[kind] &&
              !(kind === "renew" && row.renewed) && (
                <Button
                  key={kind}
                  size="sm"
                  variant={kind === "renew" ? "ghost" : "outline"}
                  aria-label={labels[kind] + " " + row.tag}
                  onClick={() => open({ kind, row })}
                >
                  {labels[kind]}
                </Button>
              ),
          )}
        </div>
      );
    }
    return [
      {
        header: "Equipment",
        accessorKey: "name",
        cell: ({ row: { original: r } }) => (
          <>
            <strong>{r.name}</strong>
            <small>{r.tag}</small>
          </>
        ),
      },
      {
        header: "Status",
        id: "status",
        cell: ({ row }) => <Status row={row.original} />,
      },
      {
        header: "Borrower",
        accessorKey: "borrower",
        cell: ({ row }) => row.original.borrower ?? "—",
      },
      {
        header: "Due date",
        accessorKey: "due",
        cell: ({ row: { original: r } }) =>
          r.due ? (
            <>
              <time dateTime={r.due}>{date(r.due)}</time>
              {r.renewed && <small>Renewed</small>}
            </>
          ) : (
            "—"
          ),
      },
      {
        id: "actions",
        header: "Actions",
        cell: ({ row }) => actions(row.original),
      },
    ];
  }, [allowed]);
  return (
    <>
      <div className="title">
        <h1>Equipment</h1>
        {allowed.add && (
          <Button onClick={() => open({ kind: "add" })}>
            <Plus />
            Add equipment
          </Button>
        )}
      </div>
      <section className="directory lending" aria-label="Equipment register">
        <div className="toolbar">
          <div className="search-field">
            <Search size={16} />
            <Input
              data-guide="asset-search"
              aria-label="Search equipment or borrower"
              type="search"
              placeholder="Search name, tag or borrower"
              value={query}
              onChange={(e) => search(e.target.value)}
            />
          </div>
          <select
            aria-label="Organization"
            data-guide="branch"
            value={data.org}
            onChange={(e) => location.assign("/lending/" + e.target.value)}
          >
            {data.organizations.map((o) => (
              <option key={o.id} value={o.id}>
                {o.name}
              </option>
            ))}
          </select>
        </div>
        <fieldset
          className="loan-filters"
          data-guide="loan-status"
          aria-label="Filter equipment"
        >
          {filters.map((f) => (
            <button
              key={f}
              aria-pressed={filter === f}
              onClick={() => select(f)}
            >
              {f} <span>{data.rows.filter((r) => matches(r, f)).length}</span>
            </button>
          ))}
        </fieldset>
        <DataTable
          rows={rows}
          rowKey={(r) => String(r.id)}
          label="Equipment"
          empty={
            data.rows.length
              ? "No matches. Try a different search or filter."
              : "No equipment in this organization yet."
          }
          columns={columns}
        />
      </section>
      {operation && (
        <LoanDialog
          op={operation}
          data={data}
          csrf={csrf}
          close={() => open(null)}
        />
      )}
    </>
  );
}

function LoanDialog({
  op,
  data,
  csrf,
  close,
}: {
  op: Operation;
  data: Inventory;
  csrf: string;
  close: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, fail] = useState("");
  useLayoutEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    const form = new FormData(event.currentTarget);
    const change =
      op.kind === "add"
        ? { kind: "add", name: form.get("name"), tag: form.get("tag") }
        : {
            kind: op.kind,
            asset: op.row.id,
            revision: op.row.revision,
            borrower:
              op.kind === "issue" ? Number(form.get("borrower")) : undefined,
          };
    setBusy(true);
    fail("");
    try {
      const response = await fetch("/lending/change", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Accept: "application/json",
          "X-CSRF-TOKEN": csrf,
        },
        redirect: "error",
        body: JSON.stringify({ org: data.org, change }),
      });
      if (response.ok) {
        sessionStorage.setItem("platform.notice", notices[op.kind]);
        location.reload();
        return;
      }
      const messages: Record<number, string> = {
        403: "Your access changed. Refresh to see available actions.",
        409:
          op.kind === "add"
            ? "This tag is already in use. Enter a different tag."
            : "This loan changed. Refresh before trying again.",
        422:
          op.kind === "add"
            ? "Check the equipment name and tag."
            : "Select an active borrower in this organization.",
      };
      fail(
        messages[response.status] ?? "Unable to save. Refresh and try again.",
      );
    } catch {
      fail("Check your connection and refresh to confirm the current status.");
    }
    setBusy(false);
  }
  return (
    <dialog
      className="loan-dialog"
      ref={ref}
      aria-labelledby="loan-title"
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) close();
      }}
    >
      <form onSubmit={submit}>
        <h2 id="loan-title">{labels[op.kind]}</h2>
        {op.kind === "add" ? (
          <>
            <label htmlFor="asset-name">
              Equipment name
              <Input id="asset-name" name="name" required maxLength={100} />
            </label>
            <label htmlFor="asset-tag">
              Asset tag
              <Input
                id="asset-tag"
                name="tag"
                required
                maxLength={32}
                pattern="[A-Za-z0-9._\-]+"
                aria-describedby="tag-help"
              />
            </label>
            <p id="tag-help">
              Use letters, numbers, periods, underscores or hyphens.
            </p>
          </>
        ) : (
          <>
            <p>
              <strong>{op.row.name}</strong> · {op.row.tag}
            </p>
            {op.kind === "issue" ? (
              <>
                <label>
                  Borrower
                  <select name="borrower" required defaultValue="">
                    <option value="" disabled>
                      Choose a member
                    </option>
                    {data.borrowers.map((b) => (
                      <option key={b.id} value={b.id}>
                        {b.name} (#{b.id})
                      </option>
                    ))}
                  </select>
                </label>
                <p>
                  {data.borrowers.length
                    ? "Due in seven days."
                    : "There are no active members to borrow equipment."}
                </p>
              </>
            ) : (
              <p>
                {op.kind === "return"
                  ? "Confirm that " +
                    op.row.borrower +
                    " returned this item. It will be available immediately."
                  : "Extend " +
                    op.row.borrower +
                    "’s loan by seven days from " +
                    date(op.row.due!) +
                    ". A loan can only be renewed once."}
              </p>
            )}
          </>
        )}
        {error && <p role="alert">{error}</p>}
        <footer>
          <Button
            type="button"
            variant="outline"
            disabled={busy}
            onClick={close}
          >
            Cancel
          </Button>
          <Button
            disabled={busy || (op.kind === "issue" && !data.borrowers.length)}
          >
            {busy ? "Saving…" : labels[op.kind]}
          </Button>
        </footer>
      </form>
    </dialog>
  );
}
