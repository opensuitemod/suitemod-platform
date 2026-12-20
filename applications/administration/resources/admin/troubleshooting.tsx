import { useState } from "react";
import {
  Activity,
  Mail,
  ListRestart,
  CheckCircle2,
  TriangleAlert,
} from "lucide-react";
import { Input } from "@suitemod/admin";
import { root, type Context, type Model } from "./types";
import { Delivery, purposes } from "./identity";

type Report = NonNullable<Model["operations"]>;
const pages = [
  { key: "logs", label: "Logs", icon: Activity, href: "troubleshooting" },
  {
    key: "jobs",
    label: "Failed jobs",
    icon: ListRestart,
    href: "troubleshooting?tab=jobs",
  },
  { key: "mail", label: "Email delivery", icon: Mail, href: "delivery" },
];

function Logs({ logs }: Pick<Report, "logs">) {
  const [search, setSearch] = useState("");
  const rows = logs.filter((log) =>
    (log.area + " " + log.status + " " + log.occurred)
      .toLowerCase()
      .includes(search.trim().toLowerCase()),
  );
  return (
    <section className="box">
      <h2>Application errors</h2>
      <p>
        Latest 100 server errors and rate limits from the last 30 days, in UTC.
        For account and permission changes see{" "}
        <a href={root + "activity"}>Activity history</a>.
      </p>
      {logs.length > 0 && (
        <label htmlFor="log-filter">
          Filter by area, time or HTTP status
          <Input
            id="log-filter"
            type="search"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </label>
      )}
      {!logs.length ? (
        <Empty text="No application errors recorded." />
      ) : !rows.length ? (
        <p>No matching errors.</p>
      ) : (
        rows.map((log, index) => (
          <div key={index} className="review">
            <h3>
              {log.area} · HTTP {log.status}
            </h3>
            <p>{log.occurred} UTC</p>
            <p>
              {log.status === 429
                ? "The request limit was reached. Wait before trying again."
                : "Check the server log at this time for the cause."}
            </p>
          </div>
        ))
      )}
    </section>
  );
}
function Empty({ text }: { text: string }) {
  return (
    <div className="sm-diagnostic-empty">
      <CheckCircle2 size={18} aria-hidden />
      {text}
    </div>
  );
}
function Jobs({ jobs }: Pick<Report, "jobs">) {
  return (
    <section className="box">
      <h2>Account email jobs</h2>
      <p>
        Latest 100 failures, retries and delays. Check{" "}
        <a href={root + "delivery"}>Email delivery</a> for the recipient and
        available resend actions.
      </p>
      {!jobs.length && <Empty text="No failed or delayed jobs recorded." />}
      {jobs.map((job, index) => (
        <div key={index} className="review">
          <h3>
            <TriangleAlert size={16} aria-hidden className="job-alert" />
            {purposes[job.purpose] ?? "Account notice"} ·{" "}
            {job.overdue ? "Overdue" : job.state}
          </h3>
          <p>
            {job.created} UTC · {job.transport} · {job.attempts}{" "}
            {job.attempts === 1 ? "attempt" : "attempts"}
          </p>
          {job.error && <p>{job.error}</p>}
          <p>
            {job.overdue
              ? "Check that accounts:deliver is running with the correct transport."
              : job.due
                ? "Next attempt " + job.due + " UTC."
                : job.state === "failed"
                  ? "Check the sender settings and provider status before issuing another message."
                  : "Check the recipient address and provider feedback before sending more email."}
          </p>
        </div>
      ))}
    </section>
  );
}
export function Troubleshooting(ctx: Context) {
  const { operations, delivery } = ctx.model;
  const active = delivery
    ? "mail"
    : new URLSearchParams(location.search).get("tab") === "jobs"
      ? "jobs"
      : "logs";
  return (
    <div className="sm-reading">
      <h1>Troubleshooting</h1>
      <nav className="diagnostic-links" aria-label="Troubleshooting sections">
        {pages.map(({ key, label, href, icon: Icon }) => (
          <a
            key={key}
            href={root + href}
            aria-current={active === key ? "page" : undefined}
          >
            <Icon size={16} aria-hidden />
            {label}
          </a>
        ))}
      </nav>
      {delivery ? (
        <Delivery {...ctx} />
      ) : (
        operations &&
        (active === "jobs" ? (
          <Jobs jobs={operations.jobs} />
        ) : (
          <Logs logs={operations.logs} />
        ))
      )}
    </div>
  );
}
