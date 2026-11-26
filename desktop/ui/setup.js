// Setup Assistant. Mirrors OnboardingView.swift.

import { SpriteSheet, CrabPlayer } from "./crab.js";
import { $, h, invoke } from "./shared.js";

const stepEl = $("#step");
const back = $("#back");
const next = $("#next");
const dots = $("#dots");

let step = 0;
let status = null;
let result = { text: "", kind: "" };
let busy = false;
let autostart = false;
let sheet;

const cli = (...args) => invoke("cli", { args });

async function refresh() {
  try { status = JSON.parse((await cli("status", "--json")).stdout); } catch { status = null; }
  try { autostart = await invoke("autostart", {}); } catch {}
}

async function act(fn) {
  busy = true;
  render();
  try {
    const r = await fn();
    result = r.ok === false
      ? { text: (r.stderr || r.stdout || "Something went wrong").trim().split("\n").pop(), kind: "error" }
      : { text: r.message || "Done", kind: "ok" };
  } catch (e) {
    result = { text: String(e), kind: "error" };
  }
  busy = false;
  await refresh();
  render();
}

function crab(mood) {
  const c = h("canvas");
  if (sheet) new CrabPlayer(sheet, c, mood);
  return c;
}

const steps = [
  () => [
    crab("idle"),
    h("h1", {}, "Meet Claudia"),
    h("p", {}, "A crab that lives in the corner of your screen and shows what Claude Code is doing. When Claude needs your OK, a question answered or a plan approved, you can answer right from the crab."),
    h("p", { class: "note" }, "Claudia only runs on this computer and talks to nothing on the internet."),
  ],
  () => {
    const installed = status?.hooks?.installed;
    return [
      crab(installed ? "done" : "needs_input"),
      h("h1", {}, "Connect Claude Code"),
      h("p", {}, "Claudia adds a few hooks to Claude Code's settings (~/.claude/settings.json) so it can see what Claude is doing. Your own settings and hooks stay as they are, and you can remove Claudia's any time in Settings."),
      h("button", { class: "btn primary", disabled: busy, onclick: () => act(async () => {
        const r = await cli("install-hooks");
        return r.ok ? { ok: true, message: "Connected. Claude Code picks up the hooks automatically." } : r;
      }) }, installed ? "Reinstall Hooks" : "Connect Claude Code"),
      installed && !result.text ? h("div", { class: "result ok" }, "Claude Code is connected.") : null,
    ];
  },
  () => [
    crab("idle"),
    h("h1", {}, "Notifications"),
    h("p", {}, "When the crab is hidden, Claudia tells you with a notification when Claude needs you. It also warns you before you run out of Claude usage."),
    h("button", { class: "btn", disabled: busy, onclick: () => act(async () => {
      await invoke("notify", { title: "Claudia", body: "Notifications work." });
      return { ok: true, message: "Sent. If nothing appeared, check Settings → System → Notifications." };
    }) }, "Send a Test Notification"),
  ],
  () => {
    const on = status?.statusline?.installed;
    return [
      crab("working"),
      h("h1", {}, "Usage"),
      h("p", {}, "Claudia reads your Claude plan usage from Claude Code and shows it on the crab, and the crab looks worn out when you hit a limit."),
      h("p", { class: "note" }, "Optional: in the terminal, Claude Code's statusline can send usage after every reply. Your own statusline keeps working."),
      h("button", { class: "btn", disabled: busy || on, onclick: () => act(async () => {
        const r = await cli("install-statusline");
        return r.ok ? { ok: true, message: "Live updates are on." } : r;
      }) }, on ? "Live Updates Are On" : "Also Get Live Updates in the Terminal"),
    ];
  },
  () => [
    crab("idle"),
    h("h1", {}, "Start with Windows"),
    h("p", {}, "Claudia only works while it's running. Start it when you sign in?"),
    h("label", { class: "row" },
      h("input", { type: "checkbox", checked: autostart, onchange: async (e) => {
        try { autostart = await invoke("autostart", { enable: e.target.checked }); } catch (err) { result = { text: String(err), kind: "error" }; }
        render();
      } }),
      "Launch Claudia at login"),
  ],
  () => [
    crab("done"),
    h("h1", {}, "All set"),
    h("p", {}, "Start Claude Code and the crab follows along. Click the crab to see your sessions; drag it anywhere. The tray icon has Settings, Do Not Disturb and Quit."),
  ],
];

function render() {
  stepEl.replaceChildren(...steps[step](), h("div", { class: `result ${result.kind}` }, result.text));
  back.style.visibility = step === 0 ? "hidden" : "visible";
  next.textContent = step === steps.length - 1 ? "Done" : "Continue";
  dots.replaceChildren(...steps.map((_, i) => h("span", { class: i === step ? "on" : "" })));
}

back.addEventListener("click", () => { step = Math.max(0, step - 1); result = { text: "", kind: "" }; render(); });
next.addEventListener("click", async () => {
  if (step === steps.length - 1) {
    await invoke("set_prefs", { patch: { setupDone: true } });
    window.__TAURI__.window.getCurrentWindow().close();
    return;
  }
  step += 1;
  result = { text: "", kind: "" };
  render();
});
document.addEventListener("keydown", (e) => {
  if (e.key === "Enter" && e.target.tagName !== "BUTTON") next.click();
});

(async () => {
  sheet = await SpriteSheet.load("crab.json");
  await refresh();
  render();
})();
