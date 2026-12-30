// page.js: the strip of moments across the top, and the one that is open, whole, in three columns: what it had, what it
// made of it, what came of it. What each holds is moments.js's; the closed sections below are sections.js's.
// All of it comes from serve.py on this computer, is held 10 minutes in this page's memory, and is never saved.
"use strict";
const WINDOW_MS = MomentsLib.KEEP_MS;
const $ = id => document.getElementById(id);
const clock = ms => new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: false });
const span = ms => ms < 950 ? Math.max(0, Math.round(ms / 10) * 10) + " ms" : ms < 90000 ? (ms / 1000).toFixed(ms < 10000 ? 1 : 0) + " s" : ms < 5400000 ? Math.round(ms / 60000) + " min" : (ms / 3600000).toFixed(1) + " h";
const plain = s => String(s == null ? "" : s).replace(/_/g, " ");

// An element: h("p", {class: "q"}, "words", child, ...). Words are always set as text, never as HTML.
function h(tag, props, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) if (v != null && v !== false) { if (typeof v === "function") el[k] = v; else el.setAttribute(k, v); }
  el.append(...children.flat(9).filter(c => c != null && c !== false));
  return el;
}

const M = new MomentsLib.Moments(), words = new MomentsLib.Words(), typedHere = [];     // typedHere: {at, text, line, why, request}
const units = [];                 // [at, {units, since, nr0}]: the robot's services, from the session's snapshots
let lastN = 0, skew = 0;          // skew: this computer's clock less the robot's, as media.py found it
let live = true, heldAt = 0;      // held: the strip's right edge stays where it was
let picked = null;                // {kind, id} of the open moment when held
let past = null;                  // a moment out of the day's record: {M, got, kind, id}, or {why} while there is none to show
const from = () => past && past.M || M;      // the moments the open one is of
let opened = null, shownKey = "", rawOpen = false;
let media = null;                 // the newest /media/state.json
const now = () => live ? M.newest : heldAt;
const edge = () => live ? M.newest : heldAt;

// What each result is called and drawn as
const LOOK = {
  spoke: ["it spoke", "--spoke"], moved: ["it moved", "--moved"], light: ["its light", "--light"], did: ["something else", "--did"], asked: ["asked, no word it happened", "--did"],
  held: ["held or refused", "--held"], failed: ["failed", "--failed"], nothing: ["nothing", "--nothing"], cut: ["cut short", "--nothing"],
};
let inks = null;                  // the strip's colours, read again when the theme changes
function colours() {
  const all = getComputedStyle(document.documentElement);
  return inks = inks || Object.fromEntries(["--spoke", "--moved", "--light", "--did", "--held", "--failed", "--nothing", "--soft", "--line", "--pick", "--faint"].map(n => [n, all.getPropertyValue(n).trim()]));
}
const box = r => { const v = `var(${LOOK[r][1]})`; return ["held", "asked", "cut"].includes(r) ? `border:2px solid ${v}` : r === "nothing" ? `background:${v};height:5px;vertical-align:1px` : `background:${v}` + (r === "failed" ? ";border-top:3px solid var(--ink)" : ""); };
$("legend").append(...["spoke", "moved", "light", "did", "asked", "held", "failed", "nothing", "cut"].map(r => h("span", {}, h("i", { style: box(r) }), LOOK[r][0])));

// -- the strip ----------------------------------------------------------------------------------------------------
const LEFT = 68, CELL_Y = 4, CELL_H = 34, ROW_Y = 44, ROW_H = 13;
let hits = [];                    // [x0, x1, y0, y1, {kind, id}, words] of everything drawn
function runs() {
  const all = M.runs();
  return $("did").checked ? all.filter(r => r.steps.some(s => !["nothing", "cut"].includes(s.result))) : all;
}
function runWords(r) {
  const s = r.last;
  const what = s.acts.length ? s.acts.map(a => a.kind + ": " + a.what).join("; ") : LOOK[s.result][0];
  return `${clock(s.at)}  ${s.number}${r.steps.length > 1 ? `, the same ${r.steps.length} times` : ""}  ${what}`;
}
function drawStrip() {
  const cv = $("strip"), k = devicePixelRatio || 1, W = cv.clientWidth, H = cv.clientHeight, g = cv.getContext("2d");
  if (cv.width !== Math.round(W * k) || cv.height !== Math.round(H * k)) { cv.width = Math.round(W * k); cv.height = Math.round(H * k); }
  g.setTransform(k, 0, 0, k, 0, 0); g.clearRect(0, 0, W, H);
  const end = edge(), from = end - WINDOW_MS, x = t => LEFT + (t - from) / WINDOW_MS * (W - LEFT - 6);
  const c = colours();
  hits = [];
  g.font = "11px -apple-system, BlinkMacSystemFont, sans-serif"; g.textBaseline = "middle"; g.fillStyle = c["--soft"];
  g.fillText("steps", 0, CELL_Y + CELL_H / 2);
  g.strokeStyle = c["--line"]; g.lineWidth = 1;
  for (let m = 0; m <= 10; m += 2) {                  // the minutes, faint, with their names under the rows
    const gx = Math.round(x(end - m * 60000)) - .5;
    g.beginPath(); g.moveTo(gx, 0); g.lineTo(gx, H - 13); g.stroke();
    g.textAlign = m === 0 ? "right" : m === 10 ? "left" : "center"; g.fillText(m === 0 ? (live ? "now" : clock(end)) : `${m} min`, m === 0 ? gx + 5 : gx, H - 5);
  }
  g.textAlign = "left";
  const list = runs();
  list.forEach((r, i) => {
    if (r.last.end < from || r.first.at > end) return;
    const next = list[i + 1], x0 = Math.max(LEFT, x(r.first.at)), room = next ? x(next.first.at) - 1 : W;
    const x1 = Math.max(x0 + 2.5, Math.min(x(r.last.end), room)), res = r.last.result, w = x1 - x0;
    g.fillStyle = g.strokeStyle = c[LOOK[res][1]];
    if (res === "nothing") g.fillRect(x0, CELL_Y + CELL_H - 9, w, 9);
    else if (["held", "asked", "cut"].includes(res)) { const y = res === "cut" ? CELL_Y + CELL_H - 14 : CELL_Y + 5; g.lineWidth = 1.5; g.strokeRect(x0 + .75, y + .75, Math.max(1.5, w - 1.5), CELL_Y + CELL_H - y - 1.5); }
    else { g.fillRect(x0, CELL_Y + 5, w, CELL_H - 5); if (res === "failed") { g.fillStyle = c["--pick"]; g.fillRect(x0, CELL_Y, Math.max(w, 5), 3); } }
    if (opened && opened.kind === "step" && r.steps.some(s => s.id === opened.id)) {
      g.strokeStyle = c["--pick"]; g.lineWidth = 2; g.strokeRect(x0 - 2, CELL_Y - 2, w + 4, CELL_H + 4);
    }
    hits.push([x0, x1, CELL_Y - 4, CELL_Y + CELL_H + 3, { kind: "step", id: r.last.id }, runWords(r)]);
  });
  M.rows(from, end).forEach((row, i) => {
    const y = ROW_Y + i * ROW_H + ROW_H / 2;
    g.fillStyle = c["--soft"]; g.fillText(row.name, 0, y);
    g.strokeStyle = c["--line"]; g.lineWidth = 1; g.beginPath(); g.moveTo(LEFT, y + ROW_H / 2 - .5); g.lineTo(W - 6, y + ROW_H / 2 - .5); g.stroke();
    for (const m of row.marks) {
      const x0 = Math.max(LEFT, x(m.at)), x1 = Math.max(x0 + 4, m.end ? x(m.end) : 0);
      g.fillStyle = m.good ? c["--soft"] : c["--faint"];
      if (m.good) g.fillRect(x0, y - 4, x1 - x0, 8); else { g.strokeStyle = c["--faint"]; g.lineWidth = 1; g.strokeRect(x0 + .5, y - 3.5, x1 - x0 - 1, 7); }
      if (opened && opened.id === m.id && opened.kind !== "step") { g.strokeStyle = c["--pick"]; g.lineWidth = 2; g.strokeRect(x0 - 2, y - 6, x1 - x0 + 4, 12); }
      const said = m.open === "line" ? M.heard(m.id, words.items) : {}, line = said.text;
      hits.push([x0, x1, y - ROW_H / 2, y + ROW_H / 2, { kind: m.open, id: m.id }, `${clock(m.at)}  ${row.name === "heard" ? (line ? "“" + line + "”" : "a line") + (m.good ? ", for it" : said.unknown ? ", " + said.unknown : ", not for it") : plain(m.text)}`]);
    }
  });
}
function hitAt(e) {
  const r = $("strip").getBoundingClientRect(), px = e.clientX - r.left, py = e.clientY - r.top;
  let best = null, far = 13;                          // the nearest mark of its row, within 12 px
  for (const q of hits) if (py >= q[2] && py <= q[3]) { const d = px < q[0] ? q[0] - px : px > q[1] ? px - q[1] : 0; if (d < far) { far = d; best = q; } }
  return best && [best, px, py];
}
$("strip").onpointermove = e => {
  const got = hitAt(e), tip = $("tip");
  tip.hidden = !got;
  if (!got) return;
  tip.textContent = got[0][5];
  tip.style.top = got[0][3] + 6 + "px";
  tip.style.left = Math.max(0, Math.min(got[1] - 20, $("stripbox").clientWidth - tip.offsetWidth)) + "px";
};
$("strip").onpointerleave = () => { $("tip").hidden = true; };
$("strip").onclick = e => { const got = hitAt(e); if (got) open(got[0][4].kind, got[0][4].id); };

// -- which moment is open -------------------------------------------------------------------------------------------
function hold() { if (live) { heldAt = M.newest; live = false; } }
function noLink() { if (location.hash) history.replaceState(null, "", location.pathname); }
function follow() { live = true; picked = null; leavePast(); noLink(); render(); }
function open(kind, id) {
  hold();
  if (past && past.M && past.M.open(kind, id, [])) Object.assign(past, { kind, id }); else { leavePast(); picked = { kind, id }; }
  noLink(); render();
}
function step(by) {
  if (past) { const at = past.got && (by < 0 ? past.got.before_ms : past.got.after_ms); if (at) seek(at); return; }
  const list = runs();
  if (!list.length) return;
  let i = opened && opened.kind === "step" ? list.findIndex(r => r.steps.some(s => s.id === opened.id)) : -1;
  if (i < 0) { i = MomentsLib.lastBefore(list.map(r => [r.first.at]), opened ? opened.at : now()); if (by > 0) i = Math.max(i, -1); else i++; }
  const r = list[i + by];
  if (r) { if (!live && r.last.end > heldAt) heldAt = r.last.end; open("step", r.last.id); } else if (by > 0) follow();
}
// A link to one moment: #moment=ID@TIME, as its button copies it, or #moment=ID alone. One of the last 10 minutes opens as
// it is here; any other is read from the day's record, once the robot can be heard.
const linkOf = m => `${location.origin}/#moment=${encodeURIComponent(m.act || m.id)}@${Math.round(m.at)}`;
function openLink() {
  const m = /^#moment=([^@]+)(?:@(\d{12,14}))?$/.exec(location.hash);
  if (!m) return;
  let id;
  try { id = decodeURIComponent(m[1]); } catch { return; }
  hold();
  const kind = M.kind(id);
  if (kind) { leavePast(); picked = { kind, id }; render(); } else openPast(m[2] ? { id, at_ms: +m[2] } : { id });
}
window.addEventListener("hashchange", openLink);
$("live").onclick = () => live ? (hold(), picked = opened && { kind: opened.kind, id: opened.id }, render()) : follow();
$("back").onclick = () => step(-1);
$("fwd").onclick = () => step(1);
$("did").onchange = () => render();
document.addEventListener("keydown", e => {
  if (e.metaKey || e.ctrlKey || e.altKey || /^(INPUT|TEXTAREA)$/.test(e.target.tagName) && e.target.type !== "checkbox") return;
  if (e.key === "ArrowLeft") { e.preventDefault(); step(-1); }
  else if (e.key === "ArrowRight") { e.preventDefault(); step(1); }
  else if (e.key === " " && !e.target.closest("button, summary, input")) { e.preventDefault(); $("live").onclick(); }
  else if (e.key === "Escape") follow();
});

// -- the open moment ------------------------------------------------------------------------------------------------
const go = (what, text) => h("button", { class: "go", title: what.id, onclick: () => open(what.open || what.kind, what.id) }, text);
const TURN = { given: ["let through", "ok"], follows: ["follows another", ""], waits: ["queued", ""], passed: ["passed over", "warn"], refused: ["refused", "bad"], dropped: ["dropped", "warn"] };
const WENT = { did: ["done", "ok"], dropped: ["dropped", "warn"], failed: ["failed", "bad"], cut: ["cut short", "warn"] };
const WHY_FOR = { name: "it heard its name", window: "the talk was still open", touch: "it was touched", computer: "from the computer", for_me: "a model judged it was for the robot", typed: "typed" };

const NEAR_MS = 4000;             // a picture further from the moment is not the one it had
function picture(m) {
  if (past) return h("div", { class: "cap" }, m.kind === "step" ? m.made.raw && m.made.raw.seen_at_us ? `It was shown a picture, taken at ${clock(m.had.seen)}. The record keeps none.` : "It was shown no picture." : "The record keeps no picture.");
  const cv = h("canvas", { width: 640, height: 480 }), cap = h("div", { class: "cap" }, "looking for the picture it had…"), g = cv.getContext("2d");
  const say = text => { g.fillStyle = "#000"; g.fillRect(0, 0, 640, 480); cap.textContent = text; };
  say("looking for the picture it had…");
  const at = Math.round(m.had.seen);
  fetch("/media/frame.jpg?at=" + at).then(async r => {
    if (r.status !== 200) return say("no picture kept from then: the camera was shut, or this page was not open yet");
    const taken = +r.headers.get("X-Taken-At"), off = taken - at;
    if (Math.abs(off) > NEAR_MS) return say("no picture kept from this moment");
    g.drawImage(await createImageBitmap(await r.blob()), 0, 0, 640, 480);
    const faces = M.latest("humans/faces/tracked", taken + 400), fresh = faces && taken - faces[0] < 1500 ? faces[1].faces || [] : [];
    const focus = M.latest("attention/focus", taken + 400), track = focus && taken - focus[0] < 1500 ? focus[1].track : null;
    g.lineWidth = 4; g.font = "20px sans-serif";
    for (const f of fresh) {
      g.strokeStyle = g.fillStyle = f.id === track ? "#35c257" : "#d6d6dc";
      g.strokeRect(f.xmin * 640, f.ymin * 480, (f.xmax - f.xmin) * 640, (f.ymax - f.ymin) * 480);
      g.fillText(f.id + (f.facing ? ", facing it" : ""), f.xmin * 640 + 4, Math.max(20, f.ymin * 480 - 8));
    }
    cap.textContent = `${clock(taken)}, ${Math.abs(off) < 100 ? "as it looked" : span(Math.abs(off)) + (off < 0 ? " before" : " after") + " it looked"}; ${fresh.length ? fresh.length + (fresh.length > 1 ? " faces" : " face") : "no face"} marked`;
  }).catch(() => say("this page's server is not answering"));
  return h("div", {}, cv, cap);
}
function heardRow(x) {
  return h("div", { class: "answer", title: x.id }, go({ open: "line", id: x.id }, x.text ? "“" + x.text + "”" : "a line, its words not kept"),
    h("span", {}, x.unknown ? x.unknown : x.called ? "for it: " + (WHY_FOR[x.why] || plain(x.why) || "no reason given") : "not for it" + (x.score != null ? `: scored ${x.score.toFixed(2)}` : ""),
      x.by ? `; step ${x.by.step ? MomentsLib.number(x.by.step) : "?"} judged it ${x.by.for_me ? "was" : "was not"} for it` : "", x.who ? `; said by ${x.who}` : ""));
}
const BY = { heard: "heard", judged: "judged", said: "it said", did: "it did", room: "in the room" };
function happenedRow(e) {
  const t = MomentsLib.tell(e), all = from(), known = t.open && (t.open.open === "line" ? all.lines.has(t.open.id) : all.outcomes.has(t.open.id) || all.requests.has(t.open.id)), first = t.quote ? "“" + t.quote + "”" : t.words[0];
  return h("div", { class: "hap", title: `entry ${e.n}` + (e.ref ? ", " + e.ref : "") }, h("span", { class: "q" }, clock(e.at) + "  " + BY[t.by]),
    h("div", {}, known ? go(t.open, first) : first, h("span", { class: "q" }, (t.quote ? t.words : t.words.slice(1)).map(w => ", " + w).join(""))));
}
function fact(v) { return v.text === "yes" ? v.name : v.text === "no" ? v.name + ": no" : (v.name ? v.name + ": " : "") + plain(v.text); }
function inColumn(m) {
  const d = m.had, facts = h("table", { class: "facts" }, d.facts.map(r => h("tr", {}, h("td", {}, r.name),
    h("td", {}, r.values.map((v, i) => [i ? ", " : "", h("span", { class: v.changed ? "new" : "dim" }, fact(v))])),
    h("td", {}, r.ages.map(a => (a.name ? a.name + " " : "") + span(a.ms)).join(", ")))));
  return h("section", { class: "col" }, h("h3", {}, "In: what it had"),
    h("div", { class: "seen" }, picture(m), h("div", {},
      d.cause && [h("h3", {}, "It began because"), h("div", {}, d.cause.open ? go(d.cause, d.cause.text) : h("span", { title: d.cause.id }, d.cause.text))],
      m.kind === "line" && d.happened && d.heard[0] && !d.happened.entries.some(e => e.ref === m.id && e.heard) && [h("h3", {}, "It heard"), heardRow(d.heard[0])],
      d.happened ? [h("h3", { title: d.happened.exact ? "The entries of pai-world's list that it read" : "By time: this build doesn't say how far it had read" }, "What had happened since" + (d.happened.exact ? "" : ", by time")),
        d.happened.entries.length ? d.happened.entries.map(happenedRow) : h("div", { class: "dim" }, "nothing new")] : [
      h("h3", {}, "It heard"), d.heard.length ? d.heard.map(heardRow) : h("div", { class: "dim" }, "nothing new"),
      h("h3", {}, "Since the moment before"), d.events.length ? h("div", {}, d.events.map(e => plain(e.kind) + (e.n > 1 ? " ×" + e.n : "")).join(", ")) : h("div", { class: "dim" }, "nothing happened")])),
    h("h3", {}, "The world then, and how old each fact was"), d.facts.length ? facts : h("div", { class: "dim" }, "nothing from pai-world yet"));
}
function thoughtColumn(m) {
  const t = m.made, col = h("section", { class: "col" }, h("h3", {}, "Thought: what it made of it"));
  if (t.none) col.append(h("p", {}, "No model was asked: " + t.none.replace("no model: ", "a reflex of pai-") + "."));
  if (t.ended && !t.answers.length) col.append(h("p", {}, `This step ended early: ${plain(t.ended.how)}${t.ended.why ? ", " + plain(t.ended.why) : ""}.${m.came.length ? "" : " It sent nothing."}`));
  if (t.felt) col.append(h("div", { class: "answer" }, h("span", {}, "feeling" + (t.felt.since ? ", for " + span(Math.max(0, m.at - t.felt.since)) : "")), h("div", { class: t.felt.changed ? "new" : "dim" }, plain(t.felt.name))));
  for (const a of t.answers) col.append(h("div", { class: "answer" }, h("span", {}, plain(a.name)), h("div", { class: a.changed ? "new" : "dim" }, a.text)));
  if (t.lastSaw) col.append(h("div", { class: "answer" }, h("span", {}, "what it last saw" + (t.lastSaw.at ? ", " + span(Math.max(0, m.at - t.lastSaw.at)) + " before" : "")), h("div", { class: "dim" }, t.lastSaw.text)));
  if (t.withheld) col.append(h("p", { class: "warn" }, "Some of it was withheld: " + plain(t.withheld)));
  if (t.decision) col.append(h("div", { class: "answer" }, h("span", {}, "pai-mind's decision"), h("div", {}, (t.decision.acts || []).length ? t.decision.acts.map(a => [a.actor, plain(a.verb), a.setting && plain(a.setting)].filter(Boolean).join(" ")).join(", ") : t.decision.said ? "to answer in words" : "to stay quiet" + (t.decision.quiet ? ": " + plain(t.decision.quiet) : ""))));
  if (m.kind === "line" && !t.decision) col.append(h("p", { class: "q" }, m.had.heard[0] && !m.had.heard[0].called ? "It was not for the robot, so pai-mind was not asked." : "No decision from pai-mind on this line."));
  if (t.model) col.append(h("p", { class: "q" }, `First words after ${t.model.first_ms == null ? "none" : span(t.model.first_ms)}, done after ${span(t.model.end_ms)}; the model was asked ${t.model.rounds.length === 1 ? "once" : t.model.rounds.length + " times"}.`));
  if (t.raw) { const raw = h("details", { class: "raw" }, h("summary", {}, "The whole answer, as it was sent"), h("pre", {}, JSON.stringify(t.raw, null, 2))); raw.open = rawOpen; raw.ontoggle = () => { rawOpen = raw.open; }; col.append(raw); }
  return col;
}
function actRow(a, m) {
  const out = a.outcome, args = Object.entries(a.args || {}), one = M.result([a]), kind = a.kind === "voice" ? "talk" : a.kind;
  return h("div", { class: "actd" + (m.act === a.id ? " asked" : ""), title: a.id },
    h("div", {}, h("i", { style: box(one) }), h("span", { class: "what" }, kind === "talk" && a.said.length ? "speak" : [kind, plain(a.what)].filter(Boolean).join(": ")), args.length ? h("span", { class: "q" }, "  " + args.map(([k, v]) => plain(k) + " " + (typeof v === "object" ? JSON.stringify(v) : plain(v))).join(", ")) : ""),
    kind === "talk" && a.said.length && a.what && a.what !== "the answer" && !a.said.some(s => s.text === a.what) ? h("div", { class: "q" }, "asked for: " + a.what) : "",
    a.said.map(s => h("div", { class: "say" }, "“" + s.text + "”" + (s.cut ? " (cut short)" : ""))),
    a.choice ? h("div", {}, "pai-choice: ", h("span", { class: "warn" }, plain(a.choice.how) + (a.choice.code ? ", " + plain(a.choice.code) : ""))) : "",
    a.turns.map(t => h("div", {}, "pai-act: ", h("span", { class: (TURN[t.turn] || [])[1] }, (TURN[t.turn] || [plain(t.turn)])[0]), t.why ? ", " + plain(t.why) : "", h("span", { class: "q" }, "  " + clock(t.at)))),
    out ? h("div", {}, `${plain(out.who)}: `, h("span", { class: (WENT[out.outcome] || [])[1] }, (WENT[out.outcome] || [plain(out.outcome)])[0]), out.why ? ", " + plain(out.why) : "", out.by ? ", by " + plain(out.by) : "", out.took_ms ? h("span", { class: "q" }, "  after " + span(out.took_ms)) : "",
      (out.undone || []).map(u => h("div", { class: "q" }, `not done: ${plain(u.what)}, `, h("span", { class: (WENT[u.outcome] || [])[1] }, (WENT[u.outcome] || [plain(u.outcome)])[0]), u.why ? ", " + plain(u.why) : "", u.by ? ", by " + plain(u.by) : "")))
      : a.choice || a.what === "the answer" || a.turns.some(t => ["passed", "refused", "dropped"].includes(t.turn)) ? "" : h("div", { class: "q" }, a.started ? "under way since " + clock(a.started) : !past && m.at > M.newest - 5000 ? "no word yet of how it went" : "no part said how it went"));
}
function outColumn(m) {
  return h("section", { class: "col" }, h("h3", {}, "Out: what came of it"), m.came.length ? m.came.map(a => actRow(a, m)) : h("p", { class: "dim" }, m.result === "cut" ? "Nothing: it was cut short." : m.result === "failed" ? "Nothing: it failed." : m.kind === "line" ? "Nothing came of it." : "Nothing: it chose to do nothing."));
}
function render() {
  const list = runs(), pick = live ? (list.length ? { kind: "step", id: list[list.length - 1].last.id } : null) : picked;
  opened = past ? past.M ? past.M.open(past.kind, past.id, []) : null : pick && M.open(pick.kind, pick.id, words.items);
  if (!opened && !live && !past && (picked || !location.hash) && M.newest) { live = true; picked = null; noLink(); return render(); }     // a forget took it, or its ten minutes
  const run = opened && !past && opened.kind === "step" ? M.runs().find(r => r.steps.some(s => s.id === opened.id)) : null;
  const key = opened ? JSON.stringify([opened.kind, opened.id, opened.act, run && run.steps.length, opened.result, opened.had, opened.made, opened.came]) : past ? past.why : "";
  if (key !== shownKey) {
    shownKey = key;
    const box2 = $("moment"), tops = [...box2.querySelectorAll(".col")].map(c => c.scrollTop), same = box2.dataset.id === (opened && opened.id);
    if (!opened) box2.replaceChildren(h("p", { class: "q" }, past ? past.why : $("did").checked && M.newest ? "It did nothing in the last 10 minutes." : "Waiting for the first moment…"));
    else {
      const shown = opened, n = run ? run.steps.length : 1, [name, col] = LOOK[opened.result];
      box2.replaceChildren(h("div", { class: "title" }, h("h2", { title: opened.id }, opened.title[0].toUpperCase() + opened.title.slice(1)), h("span", { class: "mono" }, clock(opened.at)),
        h("span", { class: "chip", style: opened.result === "nothing" || opened.result === "cut" ? "" : `color:var(${col})` }, name),
        opened.took != null ? h("span", { class: "q" }, (opened.kind === "line" ? "its answer was ready after " : "the model took ") + span(opened.took)) : "",
        n > 1 ? h("span", { class: "q" }, `the same, ${n} times, ${span(run.last.end - run.first.at)}`) : "",
        past ? h("span", { class: "q" }, "from the day's record, " + new Date(opened.at).toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })) : "",
        h("button", { id: "link", title: "Copy a link that opens this moment, on a computer that may watch this robot", onclick: e => navigator.clipboard.writeText(linkOf(shown)).then(() => { e.target.textContent = "copied"; }, () => { location.hash = linkOf(shown).split("#")[1]; }) }, "copy its link")),
        h("div", { class: "plainly" }, MomentsLib.plainly(opened).map(([who, what]) => h("div", {}, h("b", {}, who + " "), what))),
        h("div", { class: "cols" }, inColumn(opened), thoughtColumn(opened), outColumn(opened)));
      if (same) box2.querySelectorAll(".col").forEach((c, i) => { c.scrollTop = tops[i] || 0; });
    }
    box2.dataset.id = opened ? opened.id : "";
  }
  drawStrip();
  $("live").classList.toggle("on", live); $("live").textContent = live ? "Live" : "Held: go live";
  $("when").textContent = M.newest ? (live ? "" : "held at ") + clock(now()) : "";
  const g = M.latest("gate/hold", now()), on = g && Array.isArray(g[1].scopes) && g[1].scopes.length;
  $("hold").textContent = on ? `held still: ${g[1].scopes.map(plain).join(", ")}${g[1].why ? " (" + plain(g[1].why) + ")" : ""} since ${clock(g[0])}` : "";
  if (window.renderSections) renderSections(now());
}

// -- what comes in ----------------------------------------------------------------------------------------------------
let due = 0;
function soon() { if (!due) due = setTimeout(() => { due = 0; if (!document.hidden) render(); }, 120); }
document.addEventListener("visibilitychange", () => { if (!document.hidden) soon(); });
window.addEventListener("resize", soon);
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => { inks = null; soon(); });
// Everything this page holds of the robot goes with what the server let go of: on a forget, and when none could be heard.
function letGo() { typedHere.length = 0; letGoOfRecord(); letGoOfPicture(); }
function take(items) {
  for (const [n, item] of items) {
    if (n <= lastN) continue;
    lastN = n;
    const [kind, topic, at, body] = item;
    if (topic === "memory/forgot" || topic === "memory/forgot_one") { words.forget(at); letGo(); }
    if (kind === "x") letGo();
    if (kind === "u") MomentsLib.insert(units, [at, body]); else M.add(item);
  }
  if (live || M.newest - heldAt > WINDOW_MS) M.trim();
  while (units.length > 1 && units[1][0] < M.newest - WINDOW_MS) units.shift();       // one from before stays: the baseline
  while (typedHere.length && typedHere[0].at < M.newest - WINDOW_MS) typedHere.shift();
  soon();
}
const CONN = { idle: "starting", starting: "starting", connecting: "connecting", locked: "someone else is testing on it: waiting for them", live: "live", down: "no answer", record: "no robot: a kept record, by a link or a time" };
function connWhy(c) {                            // while it tries again, why the last try failed
  if (!c.error || (c.state !== "down" && c.state !== "connecting")) return "";
  return c.state === "down" ? ": " + c.error : " (try " + c.attempt + "). The last try: " + c.error;
}
function connect() {
  const es = new EventSource("/events");
  es.onmessage = e => { try { take(JSON.parse(e.data)); } catch (err) { console.error("a message not read", err); } };
  es.addEventListener("lamp", e => {
    const c = JSON.parse(e.data);
    letGoOfRecord();                              // a forget isn't heard while the robot isn't
    if (["live", "record"].includes(c.state)) openLink(); else soon();
    $("robot").textContent = c.lamp; document.title = "Robot Monitor: " + c.lamp;
    $("conn").className = c.state === "live" ? "live" : ""; $("top").hidden = c.state === "record"; $("conn").lastChild.textContent = (CONN[c.state] || c.state) + connWhy(c);
  });
  es.onerror = () => {                            // the server is gone, or was begun again: it sends all it has anew
    M.clear(); words.forget(0); letGo(); units.length = 0; lastN = 0; soon();
    $("conn").className = ""; $("conn").lastChild.textContent = "this page's server is not answering";
  };
}
async function pollMedia() {                       // the words, once a second; asking also keeps the pictures coming
  try {
    const r = document.hidden ? null : await fetch("/media/state.json");
    if (r && r.ok) { const gone = media && media.gone; media = await r.json(); skew = media.skew || 0; if (media.gone !== gone) { words.forget(0); soon(); } if (words.take(media.events, skew, M.newest || Date.now() - skew)) soon(); }
  } catch { /* the stream says that the server is gone */ }
  setTimeout(pollMedia, 1000);
}
document.addEventListener("DOMContentLoaded", () => { connect(); pollMedia(); });       // once every script is there
