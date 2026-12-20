import { useEffect, useRef, useState } from "react";
import {
  NotificationCenter,
  type InboxAction,
  type InboxItem,
} from "@suitemod/admin";
import { root, type Context } from "./types";

type Page = { unread: number; items: InboxItem[]; more: boolean };
const endpoint = root + "notifications";
async function request<T>(url: string, options: RequestInit = {}): Promise<T> {
  const response = await fetch(url, {
    ...options,
    redirect: "error",
    cache: "no-store",
  });
  if (!response.ok) throw new Error("Notification request failed");
  return response.json();
}
function update(csrf: string, payload: object) {
  return request<{ unread: number }>(endpoint, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Accept: "application/json",
      "X-CSRF-TOKEN": csrf,
    },
    body: JSON.stringify(payload),
  });
}
export function Inbox({ csrf, initial }: { csrf: string; initial: number }) {
  const [unread, setUnread] = useState(initial);
  const [items, setItems] = useState<InboxItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [more, setMore] = useState(false);
  const [error, setError] = useState("");
  const sequence = useRef(0);

  useEffect(() => {
    const controller = new AbortController();
    async function count() {
      if (document.hidden) return;
      const current = sequence.current;
      try {
        const data = await request<{ unread: number }>(endpoint + "?count", {
          signal: controller.signal,
        });
        if (current === sequence.current) setUnread(data.unread);
      } catch {
        // Opening the inbox offers an explicit retry if the session is unavailable.
      }
    }
    document.addEventListener("visibilitychange", count);
    return () => {
      controller.abort();
      document.removeEventListener("visibilitychange", count);
    };
  }, []);

  async function run(work: () => Promise<void>) {
    if (loading) return false;
    sequence.current++;
    setError("");
    setLoading(true);
    try {
      await work();
      return true;
    } catch {
      setError("Notifications could not be updated.");
      return false;
    } finally {
      sequence.current++;
      setLoading(false);
    }
  }
  function load(append = false) {
    void run(async () => {
      const after = append ? items.at(-1)?.id : null;
      if (!after) {
        setItems([]);
        setMore(false);
      }
      const data = await request<Page>(
        endpoint + (after ? "?before=" + after : ""),
      );
      setItems([
        ...(after ? items : []),
        ...data.items.map((item) => ({
          ...item,
          created: item.created + " UTC",
        })),
      ]);
      setMore(data.more);
      setUnread(data.unread);
    });
  }
  function change(action: InboxAction, id: string) {
    return run(async () => {
      const data = await update(csrf, { action, id });
      setItems(
        items
          .filter((row) => action !== "dismiss" || row.id !== id)
          .map((row) =>
            action === "all" || row.id === id
              ? { ...row, unread: action === "unread" }
              : row,
          ),
      );
      setUnread(data.unread);
      if (action === "dismiss" && items.length === 1 && more) {
        const first = await request<Page>(endpoint);
        setItems(
          first.items.map((item) => ({
            ...item,
            created: item.created + " UTC",
          })),
        );
        setMore(first.more);
      }
    });
  }
  return (
    <NotificationCenter
      unread={unread}
      items={items}
      loading={loading}
      error={error}
      onRefresh={() => load()}
      onLoadMore={more ? () => load(true) : undefined}
      onChange={change}
    />
  );
}

export function NotificationPreferences({
  model,
  csrf,
  notify,
}: Pick<Context, "model" | "csrf" | "notify">) {
  const info = model.security!;
  const [enabled, setEnabled] = useState(info.emailAccess);
  const [busy, setBusy] = useState(false);
  async function toggle() {
    setBusy(true);
    setEnabled(!enabled);
    try {
      await update(csrf, { action: "email", enabled: !enabled });
      notify("Notification preferences saved");
    } catch {
      setEnabled(enabled);
      notify("Could not save your notification preferences.", true);
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="box">
      <h2>Notifications</h2>
      <p>
        Access changes appear in your inbox. Security alerts also go to your
        account email.
      </p>
      <label className="toggle">
        <input
          type="checkbox"
          checked={enabled}
          disabled={busy || !info.verified}
          onChange={() => void toggle()}
        />
        Email me when my access changes
      </label>
      {!info.verified && (
        <p>Verify your email address to enable this option.</p>
      )}
    </section>
  );
}
