// Usage alerts: once per window, level and reset period. Port of
// UsageAlertState.evaluate (macos/…/UsageAlerts.swift); pure, so it can be
// tested without a window.

import { usageWindows, formatReset } from "./shared.js";

const RANK = { warn: 1, critical: 2, exhausted: 3 };

function alert(window, label, level, percent, resetsAt) {
  const title = level === "exhausted" ? "Claude usage limit reached" : `Claude ${label} usage at ${Math.round(percent)}%`;
  const body = resetsAt
    ? `Resets ${formatReset(resetsAt)}.`
    : level === "exhausted" ? "Claude stops until the limit resets." : "Almost at the limit.";
  return { window, level, title, body };
}

/** (sent state, usage, {enabled, warn, critical}) → {alerts, next state} */
export function evaluateAlerts(sent, usage, settings) {
  if (!settings.enabled || !usage) return { alerts: [], next: sent };
  const next = { ...sent };
  const alerts = [];
  for (const w of usageWindows(usage)) {
    const level = w.percent >= settings.critical ? "critical" : w.percent >= settings.warn ? "warn" : null;
    const period = w.resetsAt ? Math.floor(w.resetsAt.getTime() / 1000) : null;
    if (!level) {
      delete next[w.id]; // below the thresholds: alert again next time
      continue;
    }
    const prior = next[w.id];
    if (prior && prior.period === period && RANK[prior.level] >= RANK[level]) {
      // Fell back a level: remember the lower one so a rise alerts again.
      if (RANK[prior.level] > RANK[level]) next[w.id] = { level, period };
      continue;
    }
    next[w.id] = { level, period };
    alerts.push(alert(w.id, w.label, level, w.percent, w.resetsAt));
  }
  const e = usage.exhausted;
  if (e) {
    const period = Math.floor(e.since_ms / 1000);
    if (next.exhausted?.period !== period) {
      next.exhausted = { level: "exhausted", period };
      alerts.push(alert("exhausted", "usage", "exhausted", 100, e.resets_at ? new Date(e.resets_at * 1000) : null));
    }
  } else {
    delete next.exhausted;
  }
  return { alerts, next };
}
