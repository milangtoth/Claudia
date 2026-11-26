// The crab window. Mirrors the macOS app's PetView / PetStore / AppDelegate.

import { SpriteSheet, CrabPlayer } from "./crab.js";
import { promptCard } from "./cards.js";
import { $, h, invoke, listen, Client, usageWindows, usageSummary, formatReset } from "./shared.js";
import { evaluateAlerts } from "./alerts.js";

const stack = $("#stack");
const above = $("#above");
const canvas = $("#crab");

const client = new Client("pet");
let state = { mood: "idle", headline: "Idle", sessions: [], prompts: [], dnd: false, usage: null, focus_session: null };
let connected = false;
let prefs = {};
let info = { shortcut: "Ctrl+Alt+Shift+C" };
let hover = false;
let hoverOff = null;
let expanded = false;
let interactive = false;
let celebrateUntil = 0;
let knownPrompts = new Set();
let current = null; // { id, count, card }
let sheet;
let crab;

// MARK: derived state

const focusSession = () => state.sessions.find((s) => s.id === state.focus_session) || null;
const topPrompt = () => state.prompts[0] || null;
const showsExhausted = () => connected && !!state.usage?.exhausted && state.mood !== "needs_input";
function displayMood() {
  if (!connected) return "sleeping";
  if (state.mood !== "needs_input" && Date.now() < celebrateUntil) return "done";
  return state.mood;
}
const showBubble = () => hover || showsExhausted() || !["sleeping", "idle"].includes(displayMood());

/** Empty sprite rows above the highest pixel an animation draws. */
function emptyRowsAbove(name) {
  const a = sheet?.animations[name];
  if (!a) return 0;
  let top = sheet.height;
  for (const f of a.frames) for (const [part, , dy] of f.layers) for (const [, y] of sheet.parts[part] || []) top = Math.min(top, y + dy);
  return Math.max(0, Math.min(top, sheet.height));
}

function crabLook() {
  const activity = focusSession()?.activity?.kind || null;
  return showsExhausted() ? ["usage_exhausted", null] : [displayMood(), activity];
}

// MARK: rendering

const bubbleEl = h("div", { class: "bubble hidden" });

/** Always laid out, only faded: showing it on hover never changes the layout. */
function bubble() {
  const s = state;
  const f = focusSession();
  const done = s.mood === "done" && f;
  const parts = [
    h(
      "div",
      { class: "row" },
      h("div", { class: "headline" }, connected ? s.headline : "Looking for Claudia’s background service…"),
      done ? h("button", { class: "x", title: "Dismiss", onclick: () => client.dismiss(f.id) }, "×") : null,
    ),
  ];
  if (done && f.last_message) parts.push(h("div", { class: "sub message" }, f.last_message));
  const e = s.usage?.exhausted;
  if (showsExhausted() && e) {
    parts.push(h("div", { class: "sub" }, e.resets_at ? `Resets ${formatReset(new Date(e.resets_at * 1000))}` : e.auto_resume ? "Claude resumes when the limit resets" : "Waiting for the limit to reset"));
  } else if (usageWindows(s.usage).length) {
    parts.push(h("div", { class: "sub" }, usageSummary(s.usage)));
  }
  if (s.dnd) parts.push(h("div", { class: "tiny" }, "Do Not Disturb — prompts go to the Claude app"));
  bubbleEl.replaceChildren(...parts);
  bubbleEl.classList.toggle("hidden", !showBubble());
  if (showBubble()) bubbleEl.dataset.region = "bubble";
  else delete bubbleEl.dataset.region;
  return bubbleEl;
}

const MOOD_COLORS = { needs_input: "#e8913a", working: "var(--orange)", thinking: "var(--orange)", compacting: "var(--orange)", done: "var(--green)", error: "var(--red)" };

function sessionLine(s) {
  const what = {
    working: s.activity?.text || "Working",
    thinking: "Thinking…",
    needs_input: s.awaiting_app ? "Waiting for you in Claude" : "Needs your answer",
    done: s.last_message || "Done",
    error: "Hit an error",
    compacting: "Compacting",
    idle: "Idle",
    sleeping: "Asleep",
  }[s.mood] || s.mood;
  return `${s.project} · ${what}`;
}

function sessionList() {
  return h(
    "div",
    { class: "sessions", "data-region": "sessions" },
    h("h2", {}, "Claude sessions"),
    state.sessions.length ? null : h("div", { class: "muted" }, "No active sessions"),
    state.sessions.map((s) =>
      h(
        "div",
        { class: "session-row" },
        h("span", { class: "dot", style: `background:${MOOD_COLORS[s.mood] || "#999"}` }),
        h("div", { class: "main" }, h("div", { class: "name" }, s.title || s.project), h("div", { class: "line" }, sessionLine(s))),
        s.mood === "done" ? h("button", { class: "link", onclick: () => client.dismiss(s.id) }, "Clear") : null,
      ),
    ),
  );
}

function render() {
  const top = topPrompt();
  if (top) {
    if (!current || current.id !== top.id || current.count !== state.prompts.length) {
      const card = promptCard(top, state.prompts.length, { client, shortcut: info.shortcut });
      current = card && { id: top.id, count: state.prompts.length, card };
      above.replaceChildren(card ? card.el : "");
    }
    above.style.marginBottom = "6px";
  } else {
    current = null;
    const content = expanded ? sessionList() : bubble();
    if (above.firstChild !== content || above.childNodes.length !== 1) above.replaceChildren(content);
    const [mood, activity] = crabLook();
    const rows = expanded ? 0 : emptyRowsAbove(sheet?.animationName(mood, activity));
    above.style.marginBottom = `${6 - rows * 4}px`;
  }
  canvas.classList.toggle("dnd", !!state.dnd);
  canvas.title = state.headline || "Claudia";
  if (crab) crab.set(...crabLook());
  reportRegions();
}

// MARK: click-through regions

let regionsKey = "";
function reportRegions() {
  const regions = [...document.querySelectorAll("[data-region]")].map((el) => {
    const r = el.getBoundingClientRect();
    return { id: el.dataset.region, x: r.left, y: r.top, w: r.width, h: r.height };
  }).filter((r) => r.w > 0 && r.h > 0);
  const key = JSON.stringify(regions);
  if (key === regionsKey) return;
  regionsKey = key;
  invoke("set_regions", { regions });
}
new ResizeObserver(reportRegions).observe(above);
// Cards animate in; report again once they've settled.
above.addEventListener("animationend", reportRegions);
setInterval(reportRegions, 1000);

// MARK: interaction

function setInteractive(on) {
  if (interactive === on) return;
  interactive = on;
  invoke("set_interactive", { on });
}

function focusCard() {
  if (!current) return;
  setInteractive(true);
  current.card.el.tabIndex = -1;
  current.card.el.focus({ preventScroll: true });
}

function crabClicked() {
  if (topPrompt()) focusCard();
  else {
    expanded = !expanded;
    render();
  }
}

let press = null;
canvas.addEventListener("pointerdown", (e) => {
  if (e.button !== 0) return;
  press = { x: e.screenX, y: e.screenY, dragging: false };
});
canvas.addEventListener("pointermove", (e) => {
  if (!press || press.dragging) return;
  if (Math.abs(e.screenX - press.x) + Math.abs(e.screenY - press.y) > 3) {
    press.dragging = true;
    window.__TAURI__.window.getCurrentWindow().startDragging();
  }
});
canvas.addEventListener("pointerup", () => {
  if (press && !press.dragging) crabClicked();
  press = null;
});
canvas.addEventListener("pointercancel", () => (press = null));

// Clicking into a card gives the window the keyboard (it never takes it
// on its own, so clicking the crab doesn't pull focus from your terminal).
above.addEventListener("pointerdown", () => {
  if (current) setInteractive(true);
}, true);

document.addEventListener("keydown", (e) => {
  if (!current) return;
  if (e.target.tagName === "TEXTAREA" || e.target.tagName === "INPUT") {
    if (e.key === "Escape") { e.preventDefault(); e.target.blur(); current.card.el.focus({ preventScroll: true }); }
    return;
  }
  if (e.ctrlKey || e.altKey || e.metaKey) return;
  let k = null;
  if (e.key === "Enter") k = "confirm";
  else if (e.key === "Escape") k = "cancel";
  else if (/^[1-9]$/.test(e.key)) k = Number(e.key);
  if (k == null) return;
  e.preventDefault();
  current.card.key(k);
});

function setHover(on) {
  clearTimeout(hoverOff);
  if (on) {
    if (!hover) { hover = true; render(); }
  } else {
    // Short grace: a hover that flickers off for a moment shouldn't hide it.
    hoverOff = setTimeout(() => { hover = false; render(); }, 350);
  }
}

// MARK: sound, notifications, alerts, tray

let audio;
function tink() {
  try {
    audio ||= new AudioContext();
    const o = audio.createOscillator();
    const g = audio.createGain();
    o.type = "sine";
    o.frequency.value = 1568;
    g.gain.setValueAtTime(0.18, audio.currentTime);
    g.gain.exponentialRampToValueAtTime(0.001, audio.currentTime + 0.25);
    o.connect(g).connect(audio.destination);
    o.start();
    o.stop(audio.currentTime + 0.26);
  } catch {}
}

function notifyPrompt(p) {
  const body =
    p.kind === "permission" ? `${p.title}${p.subtitle ? `: ${p.subtitle}` : ""}` :
    p.kind === "question" ? p.questions?.[0]?.question || "Claude has a question" :
    "A plan is ready for review";
  invoke("notify", { title: `Claude needs you · ${p.project}`, body }).catch(() => {});
}

function processUsage() {
  const settings = { enabled: true, warn: 80, critical: 95, ...(prefs.alerts || {}) };
  const before = JSON.stringify(prefs.alertState || {});
  const { alerts, next } = evaluateAlerts(prefs.alertState || {}, state.usage, settings);
  if (JSON.stringify(next) !== before) {
    prefs.alertState = next;
    invoke("set_prefs", { patch: { alertState: next } });
  }
  // During Do Not Disturb the alert counts as sent: no backlog afterwards.
  if (state.dnd) return;
  for (const a of alerts) invoke("notify", { title: a.title, body: a.body }).catch(() => {});
}

let trayKey = "";
function updateTray() {
  const usage = usageWindows(state.usage).map(
    (w) => `${w.label} usage: ${Math.round(w.percent)}%${w.resetsAt ? ` · resets ${formatReset(w.resetsAt)}` : ""}`,
  );
  const trayInfo = {
    headline: connected ? state.headline : "Not connected",
    usage,
    dnd: !!state.dnd,
    waiting: state.prompts.length > 0,
  };
  const key = JSON.stringify(trayInfo);
  if (key === trayKey) return;
  trayKey = key;
  invoke("update_tray", { info: trayInfo });
}

// MARK: wiring

client.onState = (s) => {
  const fresh = s.prompts.filter((p) => !knownPrompts.has(p.id));
  knownPrompts = new Set(s.prompts.map((p) => p.id));
  state = s;
  if (!s.prompts.length || s.mood !== "needs_input") expanded = false;
  if (!s.prompts.length) setInteractive(false);
  if (fresh.length) {
    if (prefs.promptSound !== false) tink();
    if (prefs.hidden) notifyPrompt(fresh[0]);
  }
  processUsage();
  updateTray();
  render();
};
client.onResolved = (_id, by) => {
  if (by === "pet") {
    celebrateUntil = Date.now() + 1600;
    setTimeout(render, 1700);
  }
};
client.onConnection = (up) => {
  connected = up;
  updateTray();
  render();
};

listen("hover", (id) => setHover(id === "crab" || id === "bubble"));
listen("geometry", (g) => {
  stack.classList.toggle("leading", g.leading);
  stack.style.top = `${g.off_top}px`;
  regionsKey = "";
  reportRegions();
});
listen("focus-card", () => focusCard());
listen("set-dnd", (on) => client.setDnd(on));
listen("prefs", (p) => (prefs = p));

async function main() {
  prefs = await invoke("get_prefs");
  info = await invoke("app_info");
  sheet = await SpriteSheet.load("crab.json");
  crab = new CrabPlayer(sheet, canvas, "sleeping");
  render();
  await invoke("pet_ready");
  client.start();
}
main();
