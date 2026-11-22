import { SpriteSheet, CrabPlayer } from "./crab.js";

const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];

setupCopyButtons();

let sheet;
try {
  sheet = await SpriteSheet.load("crab.json");
} catch (err) {
  console.error("Claudia: couldn't load the crab", err);
  document.documentElement.classList.add("no-crab");
}

if (sheet) {
  for (const canvas of $$("canvas.crab[data-mood]")) {
    new CrabPlayer(sheet, canvas, canvas.dataset.mood, canvas.dataset.activity || null);
  }
  setupDemo(sheet);
}

// ---------------------------------------------------------------------------
// Hero demo: a scripted Claude session the crab reacts to.

function setupDemo(sheet) {
  const crab = new CrabPlayer(sheet, $("#hero-crab"), "sleeping");
  const bubble = $("#bubble");
  const log = $("#log");
  const card = $("#card");
  const chips = $$("#chips .chip[data-mood]");
  let run = 0; // bumps to cancel a running script

  const sleep = (ms, id) =>
    new Promise((resolve, reject) => setTimeout(() => (id === run ? resolve() : reject("cancelled")), ms));

  function show(mood, activity, text) {
    crab.set(mood, activity);
    bubble.textContent = text;
    for (const c of chips) {
      const on = c.dataset.mood === mood && (c.dataset.activity || null) === (mood === "working" ? activity : null);
      c.setAttribute("aria-pressed", String(on));
    }
  }

  function line(text, cls = "") {
    const li = document.createElement("li");
    li.textContent = text;
    if (cls) li.className = cls;
    log.append(li);
    while (log.children.length > 14) log.firstElementChild.remove();
  }

  function setCard(open) {
    card.hidden = !open;
    $$(".opt", card).forEach((b) => b.classList.remove("picked"));
  }

  async function intro() {
    const id = ++run;
    log.replaceChildren();
    setCard(false);
    try {
      line("$ claude", "dim");
      show("sleeping", null, "No active sessions");
      await sleep(1800, id);
      line("> fix the flaky hook test", "you");
      show("thinking", null, "Thinking…");
      await sleep(1900, id);
      line("Read(tests/end_to_end.rs)", "tool");
      show("working", "read", "Reading end_to_end.rs");
      await sleep(2300, id);
      line("Search(\"timeout\")", "tool");
      show("working", "search", "Searching for “timeout”");
      await sleep(1600, id);
      show("thinking", null, "Thinking…");
      await sleep(1300, id);
      line("Update(tests/end_to_end.rs)", "tool");
      line("  ⎿ +3 −1", "dim");
      show("working", "edit", "Editing end_to_end.rs");
      await sleep(2200, id);
      askPermission();
    } catch { /* cancelled */ }
  }

  function askPermission() {
    ++run;
    line("Bash(cargo test --workspace)", "tool");
    line("  ⎿ waiting for permission…", "dim");
    show("needs_input", null, "Claude needs you");
    setCard(true);
  }

  async function answer(kind) {
    if (card.hidden) return;
    const id = ++run;
    const btn = $(`.opt[data-answer="${kind}"]`, card);
    btn?.classList.add("picked");
    try {
      await sleep(180, id);
      setCard(false);
      if (kind === "no") {
        line("  ⎿ denied: “run only the hook tests”", "err");
        show("thinking", null, "Trying another way…");
        await sleep(2000, id);
        line("Bash(cargo test -p claudia-hook)", "tool");
        show("working", "run", "Running cargo test -p claudia-hook");
      } else {
        if (kind === "release") show("thinking", null, "Answered in the Claude app");
        if (kind === "always") line("  ⎿ always allow: cargo test", "dim");
        await sleep(kind === "release" ? 1200 : 0, id);
        show("working", "run", "Running cargo test --workspace");
      }
      await sleep(2600, id);
      line("  ⎿ test result: ok. 0 failed", "ok");
      line("Fixed the race in the end-to-end test.", "");
      show("done", null, "Done — ready for review");
    } catch { /* cancelled */ }
  }

  for (const btn of $$("[data-answer]", card)) {
    btn.addEventListener("click", () => answer(btn.dataset.answer));
  }

  document.addEventListener("keydown", (e) => {
    if (card.hidden || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.target instanceof Element && e.target.closest("input, textarea, [contenteditable]")) return;
    const map = { 1: "yes", 2: "always", 3: "no", Escape: "no" };
    if (map[e.key]) { e.preventDefault(); answer(map[e.key]); }
  });

  for (const chip of chips) {
    chip.addEventListener("click", () => {
      const { mood, activity } = chip.dataset;
      if (mood === "needs_input") return askPermission();
      ++run;
      setCard(false);
      const text = {
        sleeping: "No active sessions",
        thinking: "Thinking…",
        read: "Reading README.md",
        edit: "Editing src/server.rs",
        run: "Running cargo build",
        done: "Done — ready for review",
        error: "Something failed",
        usage_exhausted: "Claude usage limit reached",
      }[activity || mood];
      if (mood === "error") line("  ⎿ error: process exited with code 101", "err");
      if (mood === "usage_exhausted") line("  ⎿ usage limit reached · resets 15:40", "err");
      show(mood, activity || null, text);
    });
  }

  $("#replay").addEventListener("click", intro);

  // Start when the demo first scrolls into view, unless the visitor already
  // took over with a chip.
  const io = new IntersectionObserver((entries) => {
    if (entries.some((e) => e.isIntersecting)) { io.disconnect(); if (run === 0) intro(); }
  }, { threshold: 0.3 });
  io.observe($("#stage"));
}

// ---------------------------------------------------------------------------

function setupCopyButtons() {
  for (const btn of $$(".code .copy")) {
    btn.addEventListener("click", async () => {
      const text = btn.parentElement.querySelector("code").textContent;
      try {
        await navigator.clipboard.writeText(text);
        btn.textContent = "Copied";
      } catch {
        btn.textContent = "Press ⌘C";
        const range = document.createRange();
        range.selectNodeContents(btn.parentElement.querySelector("code"));
        getSelection().removeAllRanges();
        getSelection().addRange(range);
      }
      setTimeout(() => (btn.textContent = "Copy"), 1600);
    });
  }
}
