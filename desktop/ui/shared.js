// Shared by the pet, Settings and the Setup Assistant: talking to the Rust
// side and to claudiad (protocol: docs/protocol.md).

const T = window.__TAURI__;
export const invoke = (cmd, args) => T.core.invoke(cmd, args);
export const listen = (event, fn) => T.event.listen(event, (e) => fn(e.payload));

export const $ = (sel, root = document) => root.querySelector(sel);

/** Build an element: h("div", {class: "x", onclick: fn}, child, "text"). */
export function h(tag, attrs = {}, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (k === "class") el.className = v;
    else if (k === "text") el.textContent = v;
    else el.setAttribute(k, v === true ? "" : v);
  }
  for (const c of children.flat()) {
    if (c == null || c === false) continue;
    el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return el;
}

/** Live connection to claudiad: starts it if needed, reconnects with
 *  backoff, and re-reads the port each time (a port change restarts it). */
export class Client {
  constructor(name) {
    this.name = name;
    this.ws = null;
    this.connected = false;
    this.onState = () => {};
    this.onResolved = () => {};
    this.onConnection = () => {};
    this.delay = 500;
    this.stopped = false;
  }

  start() {
    this.connect();
  }

  async connect() {
    if (this.stopped) return;
    let conn;
    try {
      conn = await invoke("connection");
    } catch (e) {
      console.warn("claudiad:", e);
      return this.retry();
    }
    const ws = new WebSocket(`ws://127.0.0.1:${conn.port}/ws?token=${encodeURIComponent(conn.token)}`);
    this.ws = ws;
    ws.onopen = () => {
      this.delay = 500;
      this.send({ type: "hello", client: `Claudia-${this.name}`, version: "0.3.0" });
    };
    ws.onmessage = (m) => {
      let msg;
      try { msg = JSON.parse(m.data); } catch { return; }
      if (msg.type === "state") {
        if (!this.connected) { this.connected = true; this.onConnection(true); }
        this.onState(msg);
      } else if (msg.type === "resolved") {
        this.onResolved(msg.id, msg.by);
      } else if (msg.type === "error") {
        console.warn("claudiad error:", msg.message);
      }
    };
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      if (this.connected) { this.connected = false; this.onConnection(false); }
      this.retry();
    };
  }

  retry() {
    if (this.stopped) return;
    setTimeout(() => this.connect(), this.delay);
    this.delay = Math.min(this.delay * 2, 5000);
  }

  send(msg) {
    if (this.ws && this.ws.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify(msg));
  }

  answer(id, answer) { this.send({ type: "answer", id, answer }); }
  release(id) { this.send({ type: "release", id }); }
  dismiss(sessionId) { this.send({ type: "dismiss", session_id: sessionId }); }
  setDnd(on) { this.send({ type: "set_dnd", on }); }

  /** Stop the daemon; it is started again on the next connect. */
  async restartDaemon() {
    this.send({ type: "shutdown" });
    await invoke("daemon_stopped");
  }
}

// MARK: formatting

export const WINDOW_LABELS = { five_hour: "5-hour", seven_day: "7-day", spend: "Spend" };

/** [{id, label, percent, resetsAt: Date|null}] */
export function usageWindows(u) {
  if (!u) return [];
  const out = [];
  for (const id of ["five_hour", "seven_day", "spend"]) {
    const w = u[id];
    if (w && typeof w.used_percent === "number") {
      out.push({ id, label: WINDOW_LABELS[id], percent: w.used_percent, resetsAt: w.resets_at ? new Date(w.resets_at * 1000) : null });
    }
  }
  return out;
}

export const usageSummary = (u) =>
  usageWindows(u).map((w) => `${w.label} ${Math.round(w.percent)}%`).join(" · ");

/** "3:40 PM" today, "Tue 3:40 PM" within a week, else "Nov 30 3:40 PM". */
export function formatReset(d, now = new Date()) {
  const time = { hour: "numeric", minute: "2-digit" };
  if (d.toDateString() === now.toDateString()) return d.toLocaleTimeString([], time);
  if (d - now < 6 * 86400e3) return d.toLocaleString([], { weekday: "short", ...time });
  return d.toLocaleString([], { month: "short", day: "numeric", ...time });
}

export function sourceDescription(u) {
  if (!usageWindows(u).length) return null;
  const from = u.source === "claude_code" ? "From Claude Code" : u.source === "statusline" ? "From the statusline" : "Updated";
  if (!u.updated_at_ms) return from;
  const mins = Math.round((Date.now() - u.updated_at_ms) / 60000);
  const rel = mins < 1 ? "just now" : mins < 60 ? `${mins} min ago` : `${Math.round(mins / 60)} h ago`;
  return `${from}, ${rel}`;
}
