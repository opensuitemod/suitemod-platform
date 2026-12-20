import { Button, Input } from "@suitemod/admin";
import { useState } from "react";
import { type Context, root } from "./types";

export function Authentication({ model }: Context) {
  const settings = model.authentication!;
  return (
    <div className="sm-reading">
      <h1>Authentication</h1>
      <p>
        Installation settings come from the server environment. Run{" "}
        <code>accounts:check</code> after changing them.
      </p>
      {settings.issues.length > 0 && (
        <section className="box">
          <h2>Configuration needs attention</h2>
          <ul>
            {settings.issues.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </section>
      )}
      <section className="box">
        <h2>Local sign-in</h2>
        <p>
          {model.fixtures
            ? "This demo lets sample accounts sign in without an authenticator."
            : "A local password requires an authenticator code."}
        </p>
        <div className="review">
          <h3>Passkeys · {settings.passkeys ? "Available" : "Off"}</h3>
          <p>
            People manage their own devices and backup codes in{" "}
            <a href={root + "security"}>Security &amp; sessions</a>.
          </p>
        </div>
        <div className="review">
          <h3>Assisted recovery</h3>
          <p>
            Two officers must independently verify the account owner. Protected
            administrators use their offline emergency key.
          </p>
          <a href={root + "assist"}>Review a recovery request</a>
        </div>
      </section>
      <section className="box">
        <h2>Organization sign-in</h2>
        <p>
          {settings.oidc
            ? "OpenID Connect is configured. Only explicitly linked accounts can use this provider."
            : "To enable OpenID Connect, set an issuer, client ID, client secret and trusted scope on the server."}
        </p>
        {settings.callback && (
          <div className="review">
            <h3>Callback URL</h3>
            <code className="endpoint">{settings.callback}</code>
          </div>
        )}
        {settings.oidc && (
          <div className="review">
            <h3>Access policy</h3>
            <p>
              {settings.scope === "installation"
                ? "Installation-wide trust"
                : "Organization IDs · " + settings.scope}{" "}
              ·{" "}
              {settings.central
                ? "Central sign-in allowed"
                : "Central sign-in excluded"}
            </p>
            <p>
              {settings.providerMfa
                ? "Requires the configured provider assurance level."
                : "Requires a local authenticator after provider sign-in."}
            </p>
          </div>
        )}
        <div className="review">
          <h3>Trusted gateway · {settings.gateway ? "Configured" : "Off"}</h3>
          <p>
            A gateway needs its own verified subject mapping and MFA policy.
          </p>
        </div>
      </section>
    </div>
  );
}

export const purposes: Record<string, string> = {
  invite: "Account invitation",
  access: "Access change",
  reset: "Password reset",
  verify: "Email verification",
  support: "Approved recovery",
  linked: "Sign-in change",
  password: "Password change",
  replacement: "Authenticator replacement",
  lost: "Recovery started",
  codes: "Recovery codes",
  passkeys: "Passkey change",
  address: "Email change",
};
export function Delivery({ model, csrf }: Context) {
  const report = model.delivery!;
  const [search, filter] = useState("");
  const rows = report.messages.filter((row) =>
    [row.name, purposes[row.purpose], row.state]
      .join(" ")
      .toLowerCase()
      .includes(search.toLowerCase().trim()),
  );
  return (
    <>
      <p>
        Track account invitations, password resets, verification emails and
        security notices. If a code hasn’t arrived, check its status here.
      </p>
      <section className="box">
        <h2>
          {report.driver === "file"
            ? "Private mail folder"
            : report.driver === "smtp"
              ? "SMTP relay"
              : "Resend"}
        </h2>
        <p>
          {report.driver === "file"
            ? "Messages are saved on the server. No email leaves this installation."
            : "Accepted means the provider received a message. Inbox delivery can still fail."}
        </p>
        {report.driver === "resend" && (
          <p>
            {report.webhook
              ? "Signed delivery updates configured."
              : "Configure RESEND_WEBHOOK_SECRET to receive delivery updates."}
          </p>
        )}
        {report.problems.map((issue) => (
          <p key={issue}>{issue}</p>
        ))}
      </section>
      <section className="box">
        <h2>Recent messages</h2>
        <p>
          The latest 100 messages appear here in UTC. For eligible messages, you
          can send a new code after one minute. Only the newest code works.
        </p>
        <label htmlFor="message-search">
          Find by name, purpose or status
          <Input
            id="message-search"
            type="search"
            value={search}
            onChange={(e) => filter(e.target.value)}
          />
        </label>
        {!rows.length && (
          <p>
            {report.messages.length
              ? "No matching messages."
              : "No account messages yet."}
          </p>
        )}
        {rows.map((item) => (
          <div key={item.id} className="review delivery-row">
            <div>
              <h3>
                {purposes[item.purpose] ?? "Account notice"} ·{" "}
                <a href={root + "users/" + item.user_id + "/view"}>
                  {item.name}
                </a>
              </h3>
              <p>
                {item.created} UTC · {item.transport} · {item.state} ·{" "}
                {item.attempts} {item.attempts === 1 ? "attempt" : "attempts"}
              </p>
              {item.error && <p>{item.error}</p>}
            </div>
            {item.resend && (
              <form
                method="post"
                action={root + "delivery/resend"}
                onSubmit={(e) => {
                  if (
                    !confirm("Replace the current code for " + item.name + "?")
                  )
                    e.preventDefault();
                }}
              >
                <input type="hidden" name="_token" value={csrf} />
                <input type="hidden" name="id" value={item.id} />
                <Button variant="outline">Send new code</Button>
              </form>
            )}
          </div>
        ))}
      </section>
    </>
  );
}
