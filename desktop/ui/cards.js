// Prompt cards: permission, question and plan. Mirrors
// macos/ClaudiaPet/Sources/ClaudiaPet/PromptCards.swift.

import { h } from "./shared.js";

// MARK: pieces

function optionRow(number, label, { detail, selected = false, checkbox = null, onClick }) {
  return h(
    "button",
    { class: `option${selected ? " selected" : ""}`, type: "button", onclick: onClick },
    h("span", { class: "num" }, String(number)),
    checkbox == null ? null : h("span", { class: `check${checkbox ? " on" : ""}`, "aria-hidden": "true" }),
    h("span", { class: "label" }, h("span", { class: "title" }, label), detail ? h("span", { class: "detail" }, detail) : null),
  );
}

function feedbackField(placeholder, sendLabel, value, onInput, onSend) {
  const area = h("textarea", { rows: "1", placeholder, class: "feedback" });
  area.value = value;
  const grow = () => {
    area.style.height = "auto";
    area.style.height = `${Math.min(area.scrollHeight, 96)}px`;
  };
  area.addEventListener("input", () => { onInput(area.value); grow(); });
  area.addEventListener("keydown", (e) => {
    // Ctrl+Enter (⌘Return on macOS) sends; Enter alone adds a line.
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); onSend(); }
  });
  queueMicrotask(grow);
  const row = h("div", { class: "feedback-row" }, area, h("button", { class: "btn", type: "button", onclick: onSend }, sendLabel));
  row.autofocus = area;
  return row;
}

function codeBody(text, format) {
  const pre = h("div", { class: `code${format === "diff" ? " diff" : ""}` });
  for (const line of text.split("\n")) {
    const cls = format === "diff" ? (line.startsWith("+ ") ? "add" : line.startsWith("- ") ? "del" : "") : "";
    pre.append(h("div", { class: `line ${cls}` }, line || " "));
  }
  return pre;
}

/** `code`, **bold**, *italic* / _italic_ and [links](…) as plain text. */
function inline(text) {
  const out = [];
  const re = /(`[^`]+`|\*\*[^*]+\*\*|__[^_]+__|\*[^*\s][^*]*\*|_[^_\s][^_]*_|\[[^\]]+\]\([^)]+\))/g;
  let last = 0;
  for (const m of text.matchAll(re)) {
    if (m.index > last) out.push(text.slice(last, m.index));
    const t = m[0];
    if (t.startsWith("`")) out.push(h("code", {}, t.slice(1, -1)));
    else if (t.startsWith("**") || t.startsWith("__")) out.push(h("strong", {}, t.slice(2, -2)));
    else if (t.startsWith("[")) out.push(t.slice(1, t.indexOf("]")));
    else out.push(h("em", {}, t.slice(1, -1)));
    last = m.index + t.length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

function markdown(text) {
  const box = h("div", { class: "markdown" });
  let code = null;
  for (const raw of text.split("\n")) {
    if (raw.trim().startsWith("```")) {
      if (code) { box.append(h("pre", {}, code.join("\n"))); code = null; } else code = [];
      continue;
    }
    if (code) { code.push(raw); continue; }
    const line = raw.trim();
    if (!line) continue;
    const indent = Math.floor((raw.length - raw.trimStart().length) / 2);
    let m;
    if ((m = line.match(/^(#{1,6})\s*(.*)$/))) {
      box.append(h(`h${Math.min(m[1].length + 2, 6)}`, {}, inline(m[2])));
    } else if ((m = line.match(/^[-*]\s+(.*)$/))) {
      box.append(h("div", { class: "bullet", style: `margin-left:${indent * 12}px` }, h("span", { class: "dot" }, "•"), h("span", {}, inline(m[1]))));
    } else if ((m = line.match(/^(\d+\.)\s+(.*)$/))) {
      box.append(h("div", { class: "bullet", style: `margin-left:${indent * 12}px` }, h("span", { class: "dot" }, m[1]), h("span", {}, inline(m[2]))));
    } else {
      box.append(h("p", {}, inline(line)));
    }
  }
  if (code) box.append(h("pre", {}, code.join("\n")));
  return box;
}

function chrome(prompt, queueCount, ctx, content) {
  return h(
    "div",
    { class: "card", "data-region": "card" },
    h(
      "div",
      { class: "card-head" },
      h("span", { class: "dot-orange" }),
      h("span", { class: "project" }, prompt.project),
      prompt.session_title ? h("span", { class: "session" }, `· ${prompt.session_title}`) : null,
      h("span", { class: "spacer" }),
      queueCount > 1 ? h("span", { class: "badge" }, `1 of ${queueCount}`) : null,
    ),
    content,
    h(
      "div",
      { class: "card-foot" },
      h("button", { class: "link", type: "button", onclick: () => ctx.client.release(prompt.id) }, "Answer in Claude app"),
      h("span", { class: "spacer" }),
      h("span", { class: "hint" }, `${ctx.shortcut} to focus`),
    ),
  );
}

// MARK: cards

/** A card is { el, key(k) } where k is a number, "confirm" or "cancel".
 *  `rerender()` rebuilds it from its own state. */
function card(build) {
  const c = { el: null, key: () => {} };
  c.rerender = () => {
    const prev = c.el;
    const focusedField = prev && prev.contains(document.activeElement) && document.activeElement.tagName === "TEXTAREA";
    const hadField = prev && prev.querySelector("textarea");
    const scrollTops = prev ? [...prev.querySelectorAll(".scroll")].map((s) => s.scrollTop) : [];
    const { el, key, autofocus } = build();
    c.el = el;
    c.key = key;
    if (prev) {
      prev.replaceWith(el);
      el.querySelectorAll(".scroll").forEach((s, i) => (s.scrollTop = scrollTops[i] || 0));
    }
    // A field that just opened takes the keyboard; so does one rebuilt
    // while it had it.
    if (autofocus && (!hadField || focusedField)) {
      queueMicrotask(() => autofocus.focus());
    }
  };
  return c;
}

export function permissionCard(prompt, queueCount, ctx) {
  const p = prompt;
  let denying = false;
  let feedback = "";
  const allow = () => ctx.client.answer(p.id, { kind: "permission", choice: "allow" });
  const always = () => ctx.client.answer(p.id, { kind: "permission", choice: "allow_always" });
  const deny = () => ctx.client.answer(p.id, { kind: "permission", choice: "deny", message: feedback });
  const c = card(() => {
    const field = denying
      ? feedbackField("Tell Claude what to do differently (optional)", "Deny", feedback, (v) => (feedback = v), deny)
      : null;
    const toggleDeny = () => { denying = !denying; c.rerender(); };
    const el = chrome(p, queueCount, ctx, [
      h("div", { class: "heading" }, h("div", { class: "title" }, p.title), p.subtitle ? h("div", { class: "subtitle" }, p.subtitle) : null),
      p.body ? h("div", { class: "scroll body-scroll" }, codeBody(p.body, p.body_format)) : null,
      h("div", { class: "ask" }, "Do you want to proceed?"),
      h(
        "div",
        { class: "options" },
        optionRow(1, p.allow_label || "Yes", { onClick: allow }),
        p.always_label ? optionRow(2, p.always_label, { onClick: always }) : null,
        optionRow(p.always_label ? 3 : 2, p.deny_label || "No", { selected: denying, onClick: toggleDeny }),
      ),
      field,
    ]);
    const key = (k) => {
      if ((k === 1 || k === "confirm") && !denying) allow();
      else if (k === 2) p.always_label ? always() : toggleDeny();
      else if (k === 3 && p.always_label) toggleDeny();
      else if (k === "cancel") denying ? deny() : toggleDeny();
    };
    return { el, key, autofocus: field && field.autofocus };
  });
  c.rerender();
  return c;
}

export function questionCard(prompt, queueCount, ctx) {
  const questions = prompt.questions || [];
  const picks = new Map(); // question → Set(labels)
  const other = new Map(); // question → text
  const otherOpen = new Set();
  const single = questions.length === 1 && !questions[0].multiSelect;

  const answerFor = (q) => {
    const chosen = picks.get(q.question) || new Set();
    let labels = q.options.map((o) => o.label).filter((l) => chosen.has(l));
    if (otherOpen.has(q.question)) {
      const t = (other.get(q.question) || "").trim();
      if (t) labels = q.multiSelect ? [...labels, t] : [t];
    }
    return labels;
  };
  const complete = () => questions.every((q) => answerFor(q).length > 0);
  const submit = () => {
    if (!complete()) return;
    const answers = {};
    for (const q of questions) answers[q.question] = answerFor(q);
    ctx.client.answer(prompt.id, { kind: "question", answers });
  };
  let c;
  const toggle = (q, label) => {
    const set = new Set(picks.get(q.question) || []);
    if (q.multiSelect) {
      set.has(label) ? set.delete(label) : set.add(label);
    } else {
      set.clear();
      set.add(label);
      otherOpen.delete(q.question);
    }
    picks.set(q.question, set);
    if (single) submit();
    else c.rerender();
  };
  const toggleOther = (q) => {
    otherOpen.has(q.question) ? otherOpen.delete(q.question) : otherOpen.add(q.question);
    c.rerender();
  };

  c = card(() => {
    let autofocus = null;
    const list = questions.map((q) => {
      const chosen = picks.get(q.question) || new Set();
      let field = null;
      if (otherOpen.has(q.question)) {
        field = feedbackField("Type your answer", single ? "Send" : "OK", other.get(q.question) || "", (v) => {
          other.set(q.question, v);
          if (submitBtn) submitBtn.disabled = !complete();
        }, () => { if (single) submit(); });
        autofocus = field.autofocus;
      }
      return h(
        "div",
        { class: "question" },
        h(
          "div",
          { class: "q-meta" },
          q.header ? h("span", { class: "q-header" }, q.header.toUpperCase()) : null,
          q.multiSelect ? h("span", { class: "q-multi" }, "Select all that apply") : null,
        ),
        h("div", { class: "title" }, q.question),
        h(
          "div",
          { class: "options" },
          q.options.map((o, i) =>
            optionRow(i + 1, o.label, {
              detail: o.description,
              selected: chosen.has(o.label) && !q.multiSelect,
              checkbox: q.multiSelect ? chosen.has(o.label) : null,
              onClick: () => toggle(q, o.label),
            }),
          ),
          optionRow(q.options.length + 1, "Other…", { selected: otherOpen.has(q.question), onClick: () => toggleOther(q) }),
        ),
        field,
      );
    });
    var submitBtn = single
      ? null
      : h("button", { class: "btn primary", type: "button", onclick: submit, disabled: !complete() }, "Submit answers");
    const el = chrome(prompt, queueCount, ctx, [
      h("div", { class: "scroll questions" }, list),
      submitBtn ? h("div", { class: "actions" }, submitBtn) : null,
    ]);
    const key = (k) => {
      const q = questions.find((x) => answerFor(x).length === 0) || questions[0];
      if (!q) return;
      if (typeof k === "number" && k >= 1 && k <= q.options.length) toggle(q, q.options[k - 1].label);
      else if (k === q.options.length + 1) { otherOpen.add(q.question); c.rerender(); }
      else if (k === "confirm") submit();
      else if (k === "cancel") ctx.client.release(prompt.id);
    };
    return { el, key, autofocus };
  });
  c.rerender();
  return c;
}

export function planCard(prompt, queueCount, ctx) {
  let revising = false;
  let feedback = "";
  const approve = () => ctx.client.answer(prompt.id, { kind: "plan", approve: true });
  const keepPlanning = () => ctx.client.answer(prompt.id, { kind: "plan", approve: false, feedback });
  const c = card(() => {
    const toggle = () => { revising = !revising; c.rerender(); };
    const field = revising
      ? feedbackField("What should change? (optional)", "Send", feedback, (v) => (feedback = v), keepPlanning)
      : null;
    const el = chrome(prompt, queueCount, ctx, [
      h("div", { class: "title" }, "Claude has a plan"),
      h("div", { class: "scroll plan-scroll" }, markdown(prompt.plan || "")),
      h("div", { class: "ask" }, "Would you like to proceed?"),
      h(
        "div",
        { class: "options" },
        optionRow(1, "Yes, approve the plan", { onClick: approve }),
        optionRow(2, "No, keep planning", { selected: revising, onClick: toggle }),
      ),
      field,
    ]);
    const key = (k) => {
      if ((k === 1 || k === "confirm") && !revising) approve();
      else if (k === 2) toggle();
      else if (k === "cancel") revising ? keepPlanning() : toggle();
    };
    return { el, key, autofocus: field && field.autofocus };
  });
  c.rerender();
  return c;
}

export function promptCard(prompt, queueCount, ctx) {
  switch (prompt.kind) {
    case "permission": return permissionCard(prompt, queueCount, ctx);
    case "question": return questionCard(prompt, queueCount, ctx);
    case "plan": return planCard(prompt, queueCount, ctx);
    default: return null;
  }
}
