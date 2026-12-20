import { Draft } from "./drafts";
import { useState } from "react";
import { Button } from "@suitemod/admin";
import type { Context } from "./types";

export function Applications({ model, save, busy }: Context) {
  const [current, select] = useState("administration");
  const [settings, update] = useState(model.settings);
  const app = model.apps.find((a) => a.id === current)!;
  const state = settings[current];
  const changes = model.apps.flatMap((a) => {
    const previous = model.settings[a.id],
      next = settings[a.id];
    const items = a.modules
      .filter((m) => previous.modules[m.id] !== next.modules[m.id])
      .map((m) => m.label + " " + (next.modules[m.id] ? "on" : "off"));
    if (previous.enabled !== next.enabled)
      items.unshift(next.enabled ? "enabled" : "disabled");
    return items.length ? [a.label + " · " + items.join(", ")] : [];
  });
  return (
    <>
      <h1>Applications</h1>
      <p>
        Enable applications and their modules. Turning them off preserves their
        records.
      </p>
      <section className="box applications">
        <div className="app-list" data-guide="applications">
          {model.apps.map((a) => (
            <button
              key={a.id}
              aria-pressed={current === a.id}
              onClick={() => select(a.id)}
            >
              {a.label}
            </button>
          ))}
        </div>
        <div data-guide="settings">
          {current === "administration" ? (
            <>
              <h2>Administration</h2>
              <p>Administration is required and always enabled.</p>
              {model.sync && (
                <section className="box">
                  <h2>Standard roles</h2>
                  {!model.sync.length ? (
                    <p>All standard roles match the installed applications.</p>
                  ) : (
                    <>
                      <p>
                        Review the changes below. Custom roles and existing
                        assignments are preserved.
                      </p>
                      {model.sync.map((c) => (
                        <div key={c.role} className="review">
                          <h3>{c.role}</h3>
                          {c.conflict ? (
                            <p>
                              Resolve the conflicting role name before applying
                              updates.
                            </p>
                          ) : (
                            <>
                              <p>Add · {c.add.join(", ") || "None"}</p>
                              <p>Remove · {c.remove.join(", ") || "None"}</p>
                            </>
                          )}
                        </div>
                      ))}
                      <Button
                        disabled={busy || model.sync.some((c) => c.conflict)}
                        onClick={() => save({ kind: "sync" })}
                      >
                        Apply standard roles
                      </Button>
                    </>
                  )}
                </section>
              )}
            </>
          ) : (
            <>
              <label className="toggle">
                <input
                  type="checkbox"
                  role="switch"
                  aria-checked={state.enabled}
                  checked={state.enabled}
                  disabled={app.required}
                  onChange={() =>
                    update({
                      ...settings,
                      [current]: { ...state, enabled: !state.enabled },
                    })
                  }
                />
                Enable {app.label}
              </label>
              <div className="modules">
                {app.modules.map((m) => {
                  const dependency = app.modules.find(
                    (f) => f.id === m.requires,
                  );
                  const blocked = dependency && !state.modules[dependency.id];
                  return (
                    <div key={m.id}>
                      <label className="toggle">
                        <input
                          role="switch"
                          type="checkbox"
                          disabled={!state.enabled || !!blocked}
                          aria-checked={state.modules[m.id]}
                          checked={state.modules[m.id]}
                          onChange={() => {
                            const modules = {
                              ...state.modules,
                              [m.id]: !state.modules[m.id],
                            };
                            if (!modules[m.id]) {
                              for (const f of app.modules)
                                if (f.requires && !modules[f.requires])
                                  modules[f.id] = false;
                            }
                            update({
                              ...settings,
                              [current]: { ...state, modules },
                            });
                          }}
                        />
                        {m.label}
                      </label>
                      <p>
                        {m.description}{" "}
                        {dependency && "Requires " + dependency.label + "."}
                      </p>
                    </div>
                  );
                })}
              </div>
            </>
          )}
        </div>
      </section>
      <div className="actions">
        <Draft changed={changes.length > 0}>{changes.join(" / ")}</Draft>
        <Button
          disabled={busy}
          onClick={() => save({ kind: "applications", settings })}
        >
          Save changes
        </Button>
        {changes.length > 0 && (
          <Button variant="outline" onClick={() => update(model.settings)}>
            Discard changes
          </Button>
        )}
      </div>
    </>
  );
}

export function Appearance({ model, save, busy }: Context) {
  const [color, choose] = useState(
    localStorage.getItem("suitemod.preview") ?? model.color,
  );
  function preview(value: string) {
    choose(value);
    localStorage.setItem("suitemod.preview", value);
    applyColor(value);
  }
  return (
    <>
      <h1>Appearance</h1>
      <p>
        One brand color for all applications. Try a suggested color or choose
        your own.
      </p>
      <section className="box">
        <h2>Primary color</h2>
        <div className="swatches" data-guide="colors">
          {[
            "#2456dc",
            "#4f46e5",
            "#7e22ce",
            "#be185d",
            "#b45309",
            "#047857",
            "#0e7490",
            "#334155",
          ].map((c) => (
            <button
              key={c}
              style={{ background: c }}
              aria-label={"Preview " + c}
              aria-pressed={color === c}
              onClick={() => preview(c)}
            />
          ))}
        </div>
        <label className="toggle">
          Custom color{" "}
          <input
            type="color"
            data-guide="custom-color"
            value={color}
            onChange={(e) => preview(e.target.value)}
          />
          {color}
        </label>
        <p>
          Preview the color on any administration page in this browser before
          saving.
        </p>
      </section>
      <div className="actions">
        <Button
          disabled={busy}
          onClick={() => save({ kind: "appearance", color })}
        >
          Save changes
        </Button>
        <Button
          variant="outline"
          onClick={() => {
            preview(model.color);
            localStorage.removeItem("suitemod.preview");
          }}
        >
          Discard preview
        </Button>
      </div>
    </>
  );
}

export function applyColor(color: string) {
  if (!/^#[a-f0-9]{6}$/i.test(color)) return;
  const doc = document.documentElement.style;
  doc.setProperty("--brand", color);
  const rgb = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));
  function luminance(channels: number[]) {
    return channels.reduce((acc, channel, i) => {
      const s = channel / 255;
      return (
        acc +
        [0.2126, 0.7152, 0.0722][i] *
          (s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4)
      );
    }, 0);
  }
  // Leave headroom for links on tinted navigation and table hover backgrounds.
  function link(dark: boolean) {
    let channels = rgb;
    while (dark ? luminance(channels) < 0.46 : luminance(channels) > 0.125) {
      channels = channels.map((c) =>
        dark ? Math.ceil(c + (255 - c) * 0.08) : Math.floor(c * 0.92),
      );
    }
    return "rgb(" + channels.join(" ") + ")";
  }
  doc.setProperty("--on-action", luminance(rgb) > 0.179 ? "black" : "white");
  doc.setProperty("--light-link", link(false));
  doc.setProperty("--dark-link", link(true));
}
