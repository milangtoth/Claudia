// Renders the crab from crab.json (the same sprite sheet the macOS app ships)
// onto <canvas> elements. Mirrors macos/ClaudiaPet/.../CrabSprite.swift.

export class SpriteSheet {
  static async load(url) {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`crab.json: HTTP ${res.status}`);
    return new SpriteSheet(await res.json());
  }

  constructor(json) {
    this.width = json.width;
    this.height = json.height;
    this.moods = json.moods || {};
    this.activities = json.activities || {};
    this.transitions = json.transitions || {};
    this.states = json.states || {};
    this.parts = {};
    for (const [name, p] of Object.entries(json.parts)) {
      const pixels = [];
      (p.rows || []).forEach((row, y) => {
        [...row].forEach((ch, x) => {
          const color = json.palette[ch];
          if (ch !== "." && color) pixels.push([p.x + x, p.y + y, color]);
        });
      });
      this.parts[name] = pixels;
    }
    this.animations = {};
    for (const [name, a] of Object.entries(json.animations)) {
      const frames = (a.frames || []).map((f) => ({ ms: Math.max(f.ms || 100, 1), layers: f.layers || [] }));
      this.animations[name] = {
        loop: a.loop !== false,
        frames,
        totalMs: frames.reduce((s, f) => s + f.ms, 0),
      };
    }
  }

  /** Loop animation for a mood (+ activity while working). A key of
   *  `states` (e.g. "usage_exhausted") works as a mood too. */
  animationName(mood, activity) {
    if (this.states[mood] && this.animations[this.states[mood]]) return this.states[mood];
    if (mood === "working" && activity && this.animations[this.activities[activity]]) {
      return this.activities[activity];
    }
    return this.moods[mood] || "idle";
  }

  /** One-shot animation to play when going from `from` to `to`, or null. */
  transition(from, to) {
    let name = null;
    if (to.mood === "needs_input" && from.mood !== "needs_input") {
      name = this.transitions.enter_needs_input;
    } else if (from.mood === "sleeping" && to.mood !== "sleeping") {
      name = this.transitions.leave_sleeping;
    } else if (to.mood === "working" && (to.activity !== from.activity || from.mood !== "working")) {
      const tmpl = this.transitions.activity_change;
      const loop = this.activities[to.activity || "other"];
      if (tmpl && loop) name = tmpl.replace("{kind}", loop.replace("work.", ""));
    }
    return name && this.animations[name] ? name : null;
  }

  /** Frame `t` ms into a queue: every entry but the last plays once; the last loops. */
  frame(queue, t) {
    for (let i = 0; i < queue.length; i++) {
      const a = this.animations[queue[i]];
      if (!a || !a.frames.length) continue;
      const last = i === queue.length - 1;
      if (!last && t >= a.totalMs) { t -= a.totalMs; continue; }
      let local = last && a.loop ? t % a.totalMs : Math.min(t, a.totalMs - 1);
      for (const f of a.frames) {
        if (local < f.ms) return f;
        local -= f.ms;
      }
      return a.frames[a.frames.length - 1];
    }
    return null;
  }

  draw(ctx, frame) {
    ctx.clearRect(0, 0, this.width, this.height);
    if (!frame) return;
    for (const [part, dx, dy] of frame.layers) {
      for (const [x, y, color] of this.parts[part] || []) {
        ctx.fillStyle = color;
        ctx.fillRect(x + dx, y + dy, 1, 1);
      }
    }
  }
}

const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
const players = new Set();

/** Plays a mood on one canvas. The canvas is drawn at sprite resolution and
 *  scaled up with CSS (`image-rendering: pixelated`). */
export class CrabPlayer {
  constructor(sheet, canvas, mood = "idle", activity = null) {
    this.sheet = sheet;
    this.canvas = canvas;
    canvas.width = sheet.width;
    canvas.height = sheet.height;
    this.ctx = canvas.getContext("2d");
    this.state = { mood, activity };
    this.queue = [sheet.animationName(mood, activity)];
    this.start = performance.now();
    this.lastFrame = undefined;
    players.add(this);
    tick(performance.now());
  }

  set(mood, activity = null) {
    const next = { mood, activity: mood === "working" ? activity : null };
    const prev = this.state;
    if (prev.mood === next.mood && prev.activity === next.activity) return;
    const loop = this.sheet.animationName(next.mood, next.activity);
    const once = this.sheet.transition(prev, next);
    this.state = next;
    this.queue = once ? [once, loop] : [loop];
    this.start = performance.now();
    this.lastFrame = undefined;
    tick(performance.now());
  }

  render(now) {
    const t = reduceMotion.matches ? 0 : now - this.start;
    // With reduced motion, skip one-shots and show the loop's first frame.
    const queue = reduceMotion.matches ? this.queue.slice(-1) : this.queue;
    const frame = this.sheet.frame(queue, t);
    if (frame !== this.lastFrame) {
      this.sheet.draw(this.ctx, frame);
      this.lastFrame = frame;
    }
  }
}

let rafId = 0;
function tick(now) {
  for (const p of players) p.render(now);
  cancelAnimationFrame(rafId);
  if (!reduceMotion.matches) rafId = requestAnimationFrame(tick);
}
reduceMotion.addEventListener?.("change", () => tick(performance.now()));
