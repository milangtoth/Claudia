// Settings window. Mirrors SettingsView.swift / SettingsModel.swift.

import { SpriteSheet, CrabPlayer } from "./crab.js";
import { $, h, invoke, listen, Client, usageWindows, formatReset, sourceDescription } from "./shared.js";

const panel = $("#panel");
const footer = $("#message");
const client = new Client("settings");

let tab = "general";
let status = null;
let prefs = {};
let snapshot = null;
let connected = false;
let autostart = false;
let info = {};
let busy = null;
let ports = { ws: "", hook: "" };

// MARK: helpers

function say(text, error = false) {
  footer.textContent = text || "";
  footer.classList.toggle("error", !!error);
}

const lastLine = (s) => (s || "").trim().split("\n").filter(Boolean).pop() || "Done";

async function refresh() {
  try {
    const r = await invoke("cli", { args: ["status", "--json"] });
    status = JSON.parse(r.stdout);
    ports = { ws: String(status.ports.ws), hook: String(status.ports.hook) };
  } catch (e) {
    status = null;
    say(`Couldn't read Claudia's status: ${e}`, true);
  }
  try { autostart = await invoke("autostart", {}); } catch {}
  prefs = await invoke("get_prefs");
  render();
}

async function run(what, fn) {
  busy = what;
  say(`${what}…`);
  render();
  try {
    const r = await fn();
    if (r && r.ok === false) say(lastLine(r.stderr || r.stdout), true);
    else say(r?.message || lastLine(r?.stdout));
  } catch (e) {
    say(String(e), true);
  }
  busy = null;
  await refresh();
}

const cli = (...args) => invoke("cli", { args });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const setPrefs = (patch) => invoke("set_prefs", { patch });

function toggle(checked, onChange, disabled = false) {
  const input = h("input", { type: "checkbox", role: "switch", checked, disabled, onchange: (e) => onChange(e.target.checked) });
  return h("label", { class: "switch" }, input, h("span"));
}

function item(label, help, control) {
  return h("div", { class: "item" }, h("div", { class: "text" }, h("div", { class: "label" }, label), help ? h("div", { class: "help" }, help) : null), control);
}

const section = (title, ...items) => h("section", {}, h("h2", {}, title), h("div", { class: "group" }, items));
const button = (label, onclick, { primary = false, disabled = false } = {}) =>
  h("button", { class: `btn${primary ? " primary" : ""}`, type: "button", onclick, disabled: disabled || !!busy }, label);

// MARK: tabs

function general() {
  return [
    section(
      "Crab",
      item("Show the crab", "Hidden, Claudia notifies you when Claude needs you.", toggle(!prefs.hidden, (on) => invoke("set_hidden", { hidden: !on }).then(refresh))),
      item("Do Not Disturb", "Prompts go to the Claude app instead of the crab.", toggle(!!snapshot?.dnd, (on) => client.setDnd(on), !connected)),
      item("Crab position", "Back to the bottom-right corner of the main screen.", button("Reset Position", () => invoke("reset_position"))),
      item("Play a sound when Claude needs you", null, toggle(prefs.promptSound !== false, (on) => setPrefs({ promptSound: on }).then(refresh))),
    ),
    section(
      "Startup",
      item("Launch Claudia at login", null, toggle(autostart, async (on) => {
        try { autostart = await invoke("autostart", { enable: on }); } catch (e) { say(String(e), true); }
        render();
      })),
    ),
    section(
      "Notifications",
      item("Notifications", "Used for prompts while the crab is hidden, and for usage alerts. Windows lets you turn them off under Settings → System → Notifications.", button("Send a Test", () =>
        invoke("notify", { title: "Claudia", body: "Notifications work." }).then(() => say("Test notification sent"), (e) => say(String(e), true)),
      )),
    ),
  ];
}

function claudeCode() {
  if (!status) return [h("p", { class: "muted" }, "Reading Claudia's status…")];
  const hk = status.hooks;
  const needsRepair = hk.installed && !hk.shim_present;
  const dot = (cls) => h("span", { class: `status-dot ${cls}` });
  const cfg = status.config;
  return [
    section(
      "Connection",
      item(
        h("span", {}, dot(needsRepair ? "warn" : hk.installed ? "ok" : "bad"), needsRepair ? "Hooks need repair" : hk.installed ? "Hooks installed" : "Hooks not installed"),
        hk.installed ? `In ${hk.settings}` : "Claudia can't see Claude Code until the hooks are installed.",
        h(
          "div",
          { class: "buttons" },
          hk.installed ? button("Uninstall", () => run("Removing hooks", () => cli("uninstall-hooks"))) : null,
          button(hk.installed ? "Reinstall" : "Install Hooks", () => run("Installing hooks", () => cli("install-hooks")), { primary: !hk.installed || needsRepair }),
        ),
      ),
      item(
        h("span", {}, dot(connected ? "ok" : "bad"), connected ? `Background service running (${status.daemon.version || "?"})` : "Background service not connected"),
        "claudiad relays between Claude Code and the crab.",
        h(
          "div",
          { class: "buttons" },
          button("Restart", () => run("Restarting", async () => {
            await client.restartDaemon();
            await sleep(1500);
            return { ok: true, message: "Restarted" };
          })),
          button("Repair Connection", () => run("Repairing", async () => {
            const r = await cli("install-hooks");
            if (!r.ok) return r;
            await client.restartDaemon();
            await sleep(1500);
            return { ok: true, message: "Hooks refreshed and service restarted" };
          })),
        ),
      ),
    ),
    section(
      "Behaviour",
      item(
        "Answer questions and plans from the crab in the desktop app",
        "Claude's questions and plan approvals go to the crab first, even where Claude Code would show them itself.",
        toggle(!!cfg.intercept_pretooluse_prompts, (on) => run("Saving", () => cli("config", "intercept_pretooluse_prompts", String(on)))),
      ),
      item("Log hook events (debugging)", "Writes every hook event, including commands and file contents, to ~/.claudia/events.jsonl.", toggle(!!cfg.log_events, (on) => run("Saving", () => cli("config", "log_events", String(on))))),
    ),
    section(
      "Ports",
      item(
        "Local ports",
        "Only change these if another app already uses them.",
        h(
          "div",
          { class: "buttons" },
          h("input", { class: "port", type: "number", value: ports.ws, title: "Crab connection", oninput: (e) => (ports.ws = e.target.value) }),
          h("input", { class: "port", type: "number", value: ports.hook, title: "Hook connection", oninput: (e) => (ports.hook = e.target.value) }),
          button("Apply", () => applyPorts()),
          button("Use Defaults", () => { ports = { ws: "47823", hook: "47824" }; applyPorts(); }),
        ),
      ),
    ),
    section(
      "Troubleshooting",
      item("Diagnostics", `Config: ${cfg.path}${cfg.error ? ` — ${cfg.error}` : ""}`, button("Copy Diagnostics", copyDiagnostics)),
    ),
  ];
}

async function applyPorts() {
  const ws = Number(ports.ws), hook = Number(ports.hook);
  const valid = (p) => Number.isInteger(p) && p >= 1 && p <= 65535;
  if (!valid(ws) || !valid(hook) || ws === hook) {
    say("Ports must be two different numbers between 1 and 65535", true);
    return;
  }
  await run("Changing ports", async () => {
    // Move the hook port first if the new crab port is the old hook port,
    // so the config is never invalid in between.
    const order = ws === status?.ports.hook ? [["hook_port", hook], ["ws_port", ws]] : [["ws_port", ws], ["hook_port", hook]];
    for (const [k, v] of order) {
      const r = await cli("config", k, String(v));
      if (!r.ok) return r;
    }
    await sleep(2000);
    return { ok: true, message: "Ports changed; Claudia reconnected" };
  });
}

async function copyDiagnostics() {
  const r = await cli("status", "--json");
  const text = `Claudia ${info.version} (${info.os} ${info.arch})\nconnected: ${connected}\n${r.stdout}${r.stderr}`;
  try {
    await navigator.clipboard.writeText(text);
    say("Diagnostics copied to the clipboard");
  } catch (e) {
    say(`Couldn't copy: ${e}`, true);
  }
}

function usage() {
  if (!status) return [h("p", { class: "muted" }, "Reading Claudia's status…")];
  const cfg = status.config;
  const sl = status.statusline;
  const alerts = { enabled: true, warn: 80, critical: 95, ...(prefs.alerts || {}) };
  const saveAlerts = (patch) => setPrefs({ alerts: { ...alerts, ...patch } }).then(refresh);
  const windows = usageWindows(snapshot?.usage);
  return [
    section(
      "Where usage comes from",
      item("Read Claude Code's usage", "Claude Code keeps your plan usage in ~/.claude.json. Works with the desktop app too.", toggle(cfg.usage_from_claude_code !== false, (on) => run("Saving", () => cli("config", "usage_from_claude_code", String(on))))),
      item(
        "Live updates from the terminal",
        sl.installed
          ? "Claude Code's statusline sends usage after every reply. Your own statusline still shows."
          : "Wraps Claude Code's statusline (terminal only) for updates after every reply.",
        sl.installed
          ? button("Turn Off", () => run("Restoring statusline", () => cli("uninstall-statusline")))
          : button("Turn On", () => run("Installing statusline", () => cli("install-statusline"))),
      ),
      !sl.installed && sl.saved
        ? item("A saved statusline is waiting", "Claudia kept your original statusline from an earlier install.", button("Restore My Original Statusline Anyway", () => run("Restoring statusline", () => cli("uninstall-statusline", "--force"))))
        : null,
    ),
    section(
      "Current usage",
      windows.length
        ? windows.map((w) => item(`${w.label}: ${Math.round(w.percent)}%`, w.resetsAt ? `Resets ${formatReset(w.resetsAt)}` : null, h("span")))
        : item("No usage reported yet", "Claude Code reports usage for Claude subscriptions after a reply.", h("span")),
      windows.length ? item(sourceDescription(snapshot.usage) || "", null, h("span")) : null,
    ),
    section(
      "Alerts",
      item("Notify me about usage", "Once per level and reset period. Not during Do Not Disturb.", toggle(alerts.enabled, (on) => saveAlerts({ enabled: on }))),
      item(
        "Thresholds",
        "Warning and critical, in percent.",
        h(
          "div",
          { class: "buttons" },
          h("input", { class: "pct", type: "number", min: "50", max: "99", step: "5", value: alerts.warn, disabled: !alerts.enabled, onchange: (e) => {
            const v = Math.min(99, Math.max(50, Number(e.target.value) || 80));
            saveAlerts({ warn: v, critical: Math.max(alerts.critical, v + 1) });
          } }),
          h("input", { class: "pct", type: "number", min: "55", max: "100", step: "5", value: alerts.critical, disabled: !alerts.enabled, onchange: (e) => {
            const v = Math.min(100, Math.max(55, Number(e.target.value) || 95));
            saveAlerts({ critical: v, warn: Math.min(alerts.warn, v - 1) });
          } }),
        ),
      ),
    ),
  ];
}

let aboutCrab;
function about() {
  const canvas = h("canvas");
  SpriteSheet.load("crab.json").then((sheet) => (aboutCrab = new CrabPlayer(sheet, canvas, "idle")));
  return [
    h(
      "div",
      { class: "about" },
      canvas,
      h("h1", {}, "Claudia"),
      h("p", {}, `Version ${info.version || ""} · claudiad ${status?.version || "?"}`),
      h("p", {}, "A desktop crab for Claude Code. Not affiliated with Anthropic."),
      h("p", {}, h("button", { class: "btn", style: "margin-top:12px", onclick: () => invoke("open_window", { name: "setup" }) }, "Run Setup Assistant…")),
    ),
  ];
}

function render() {
  for (const b of document.querySelectorAll(".tabs button")) b.setAttribute("aria-selected", String(b.dataset.tab === tab));
  const scroll = panel.scrollTop;
  const focused = document.activeElement?.classList.contains("port") || document.activeElement?.classList.contains("pct");
  if (focused) return; // don't rebuild under the cursor while typing
  panel.replaceChildren(...({ general, claude: claudeCode, usage, about }[tab]()));
  panel.scrollTop = scroll;
}

for (const b of document.querySelectorAll(".tabs button")) {
  b.addEventListener("click", () => {
    tab = b.dataset.tab;
    panel.scrollTop = 0;
    render();
  });
}

client.onState = (s) => {
  const changed = !snapshot || snapshot.dnd !== s.dnd || JSON.stringify(snapshot.usage) !== JSON.stringify(s.usage);
  snapshot = s;
  if (changed) render();
};
client.onConnection = (up) => {
  connected = up;
  render();
};
listen("prefs", (p) => { prefs = p; render(); });
window.addEventListener("focus", refresh);

(async () => {
  info = await invoke("app_info");
  await refresh();
  client.start();
})();
