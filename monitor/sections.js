// sections.js: everything under the open moment, closed until asked for, and drawn only while open: the live flow and any
// topic raw, the senses now, the conversation, every step in a table, and the last 10 minutes in numbers.
"use strict";
const FLASH_MS = 1500;
const esc = s => String(s == null ? "" : s).replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const isOpen = id => $(id).open;
const flashing = (topic, t) => { const x = M.latest(topic, t); return x && t - x[0] <= FLASH_MS; };
const unitsAt = t => { const i = MomentsLib.lastBefore(units, t); return i < 0 ? null : units[i]; };
function setHtml(id, html){ const el = $(id); if (html && el.dataset.h !== html){ el.dataset.h = html; el.innerHTML = html; el.classList.remove("q"); } }

// -- the live flow: the robot's own order, with the topics that carry each step of it. A name lights as a message
// crosses; click it for its newest message -------------------------------------------------------------------------
const ARROWS = {
  senses: {to: 1, label: "the senses' features", topics: ["humans/faces/tracked", "humans/bodies/tracked", "ears/classes", "ears/level", "hearing/line",
    "name/heard", "stop/heard", "controls/touch", "controls/state", "air/state", "body/posture"]},
  world: {to: 2, label: "into one picture of now", topics: ["world/state", "world/events"]},
  think: {to: 3, label: "what the stream, the reflexes and the conversation read and say",
    topics: ["mind/decision", "thought/step", "gate/hold", "call/verdict"]},
  act: {to: 4, label: "every wish to act, to the shared action, and the head's aim", topics: ["act/request", "act/turns", "attention/focus", "body/gaze_command"]},
  back: {to: 4, label: "what each part did, back to the stream", topics: ["body/joint_states", "light/state", "act/progress"]},
};
const PILLED = new Set(Object.values(ARROWS).flatMap(a => a.topics));
const STAGES = ["what the senses make of it", "the shared world", "how it thinks", "what it does"];
$("flow").innerHTML = STAGES.map((s, i) => `<div class="stage" data-n="${i}"><b>${s}</b>` + Object.values(ARROWS).filter(a => a.to === i + 1).map(a =>
  `<div class="q">${esc(a.label)}</div><div class="pills">` + a.topics.map(t => `<button class="pill" data-t="${esc(t)}">${esc(t)}</button>`).join("") + `</div>`).join("") + `</div>`).join("");
let selected = null;
$("d-flow").addEventListener("click", e => { const p = e.target.closest(".pill"); if (p){ selected = p.dataset.t; renderFlow(now()); } });
function renderFlow(t){
  setHtml("others", [...M.topics.keys()].filter(x => !PILLED.has(x)).sort().map(x => `<button class="pill" data-t="${esc(x)}">${esc(x)}</button>`).join(""));
  $("d-flow").querySelectorAll(".pill").forEach(p => {
    const n = M.all(p.dataset.t).length;
    p.classList.toggle("flash", !!flashing(p.dataset.t, t)); p.classList.toggle("none", !n); p.classList.toggle("sel", p.dataset.t === selected);
    p.title = n + " in the last 10 minutes";
  });
  $("flow").querySelectorAll(".stage").forEach(el => el.classList.toggle("lit", Object.values(ARROWS).some(a => a.to === +el.dataset.n + 1 && a.topics.some(x => flashing(x, t)))));
  if (!selected) return;
  const x = M.latest(selected, t), text = x ? JSON.stringify(x[1], null, 2) : "No message on this topic in the last 10 minutes.";
  $("msghead").textContent = selected + (x ? ", " + clock(x[0]) : "");
  if ($("msg").textContent !== text) $("msg").textContent = text;
}

// -- the senses now: each one's newest message, and what it follows ("is it seeing my face?" answers itself) -----------
const brief = b => esc(JSON.stringify(b)).slice(0, 220);
function renderSenses(t){
  const rows = ARROWS.senses.topics.map(topic => [topic, M.latest(topic, t)]).filter(([, x]) => x);
  if (!rows.length) return;
  setHtml("senses", `<table><thead><tr><th>Sense</th><th>When</th><th>Newest</th></tr></thead><tbody>` +
    rows.map(([topic, [at, b]]) => `<tr><td class="mono">${esc(topic)}</td>` +
      `<td class="mono q">${esc(clock(at))}</td><td class="mono">${brief(b)}</td></tr>`).join("") + `</tbody></table>`);
}

// The picture of the time shown and, on it, as the bus says at that time: each face (humans/faces/tracked, 0 to 1 of the
// picture), the person's points and their box (humans/bodies/tracked), the face pai-attention attends to
// (attention/focus), and where the head is told to look (body/gaze_command, -1 to 1 from the middle).
const frame = {img: null, at: 0, asked: false, turn: 0};
function letGoOfPicture(){ frame.img = null; frame.at = 0; frame.turn++; }
async function fetchFrame(){
  if (!isOpen("d-senses") || document.hidden || frame.asked || !M.newest) return;
  frame.asked = true;
  const turn = frame.turn;
  try {
    const r = await fetch("/media/frame.jpg?at=" + Math.round(now())), at = +r.headers.get("X-Taken-At");
    if (r.status !== 200 || Math.abs(at - now()) > NEAR_MS) frame.at = 0;
    else if (at !== frame.at){ const img = await createImageBitmap(await r.blob()); if (turn === frame.turn){ frame.img = img; frame.at = at; } }
    renderFollow(now());
  } catch { frame.at = 0; }
  frame.asked = false;
}
setInterval(fetchFrame, 700);
const FRESH_MS = 1500;          // a mark older than this at the time shown is not drawn (the person has gone)
function renderFollow(t){
  const cv = $("followc"), g = cv.getContext("2d"), W = cv.width, H = cv.height;
  g.fillStyle = "#000"; g.fillRect(0, 0, W, H);
  if (frame.at) g.drawImage(frame.img, 0, 0, W, H);
  else { g.fillStyle = "#999"; g.font = "16px sans-serif"; g.fillText("no picture from this time", 14, 26); }
  const fresh = topic => { const x = M.latest(topic, t); return x && t - x[0] <= FRESH_MS ? x : null; };
  const faces = fresh("humans/faces/tracked"), bodies = fresh("humans/bodies/tracked");
  const focus = fresh("attention/focus"), gaze = fresh("body/gaze_command");
  const track = focus && focus[1].track;
  const lines = [];
  // the person: its points and a box around them, and the head's place (nose, eyes, ears) or the box's top
  let headSeen = false, personSeen = false;
  for (const b of (bodies && bodies[1].bodies) || []){
    const pts = (b.keypoints || []).map((p, i) => [p, i]).filter(([p]) => p && p.score >= 0.2);
    if (!pts.length) continue;
    personSeen = true;
    const xs = pts.map(([p]) => p.x), ys = pts.map(([p]) => p.y);
    const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
    g.strokeStyle = "#338ced"; g.setLineDash([6, 4]); g.lineWidth = 2;
    g.strokeRect(x0 * W, y0 * H, (x1 - x0) * W, (y1 - y0) * H); g.setLineDash([]);
    g.fillStyle = "#338ced";
    for (const [p] of pts){ g.beginPath(); g.arc(p.x * W, p.y * H, 3, 0, 7); g.fill(); }
    headSeen = pts.some(([, i]) => i <= 4);           // COCO: nose, eyes, ears
    lines.push(`a person, ${pts.length} of 17 points, ${headSeen ? "the head's points in the picture" : "<b class=\"warn\">no head point: the head is above or out of the picture</b>"}`);
  }
  // the faces; the one attended to in green
  const fs = (faces && faces[1].faces) || [];
  for (const f of fs){
    const on = f.id === track;
    g.strokeStyle = on ? "#35c257" : "#8e8e93"; g.lineWidth = on ? 3 : 1.5;
    g.strokeRect(f.xmin * W, f.ymin * H, (f.xmax - f.xmin) * W, (f.ymax - f.ymin) * H);
    g.fillStyle = on ? "#35c257" : "#8e8e93"; g.font = "12px sans-serif";
    g.fillText(`${f.id}${f.facing ? " facing" : ""}${on ? " · attended" : ""}`, f.xmin * W + 3, Math.max(12, f.ymin * H - 4));
  }
  // where pai-attention says the face is (the focus), and where the head is told to look (the aim)
  if (focus && focus[1].aim){
    const ax = focus[1].aim.x * W, ay = focus[1].aim.y * H;
    g.strokeStyle = "#35c257"; g.lineWidth = 1.5;
    g.beginPath(); g.moveTo(ax - 10, ay); g.lineTo(ax + 10, ay); g.moveTo(ax, ay - 10); g.lineTo(ax, ay + 10); g.stroke();
  }
  // the aim: body/gaze_command's face today; any other target it carries (a person's head, Builder 4's aim) the same way
  const aimKey = gaze ? (gaze[1].face ? "face" : Object.keys(gaze[1]).find(k => gaze[1][k] && typeof gaze[1][k].x === "number" && typeof gaze[1][k].y === "number")) : null;
  const aim = aimKey ? gaze[1][aimKey] : null;
  if (aim){
    const gx = (aim.x + 1) / 2 * W, gy = (aim.y + 1) / 2 * H;
    g.strokeStyle = "#ff9f0a"; g.lineWidth = 3;
    g.beginPath(); g.arc(gx, gy, 14, 0, 7); g.stroke();
    g.beginPath(); g.moveTo(W / 2, H / 2); g.lineTo(gx, gy); g.setLineDash([3, 4]); g.stroke(); g.setLineDash([]);
  }
  g.strokeStyle = "rgba(255,255,255,.35)"; g.lineWidth = 1;          // the picture's middle: where the head points now
  g.beginPath(); g.moveTo(W / 2 - 6, H / 2); g.lineTo(W / 2 + 6, H / 2); g.moveTo(W / 2, H / 2 - 6); g.lineTo(W / 2, H / 2 + 6); g.stroke();
  // the answer in words
  const why = focus && focus[1].why;
  let verdict;
  // #12664: with no face in the look, pai-attention aims the same field at a near person's head (the head's points,
  // or above the shoulders): say so, never "a face"
  const nearFace = fs.some(f => f.ymax - f.ymin >= 0.15);
  if (aim && aimKey === "face" && !nearFace && personSeen) verdict = `<b class="ok">Following the person</b>: no face in the picture, so the head is told to look where their head must be${headSeen ? " (the head's points)" : " (above the shoulders)"}.`;
  else if (aim) verdict = `<b class="ok">Following ${aimKey === "face" ? esc(track || "a face") : "the " + esc(aimKey)}</b>${why ? ` (${esc(why)})` : ""}: the head is told to look ${Math.abs(aim.x) < 0.1 && Math.abs(aim.y) < 0.1 ? "where it already points" : `${aim.x < -0.1 ? "left" : aim.x > 0.1 ? "right" : ""}${aim.y < -0.1 ? " up" : aim.y > 0.1 ? " down" : ""}`.trim()}.`;
  else if (fs.length && !fs.some(f => f.ymax - f.ymin >= 0.15)) verdict = `<b class="warn">Not following:</b> ${fs.length} face${fs.length > 1 ? "s" : ""} in view, each too small (across the room): the head is turned only to a near face.`;
  else if (fs.length) verdict = `<b class="warn">Not following:</b> a face is in view, but no aim was sent with it at this moment.`;
  else if (personSeen) verdict = `<b class="warn">Not following: no face in the picture.</b> A person is in view${headSeen ? "" : ", their head above or out of the frame"}, and the head follows faces only, so it stays put.`;
  else verdict = gaze ? `<span class="q">Nobody in view: the head has no aim.</span>` : `<span class="q">No aim from pai-attention at this time.</span>`;
  const key = `<div class="key q" style="margin-top:8px"><i style="background:#34c759"></i>the face attended to, and its middle ` +
    `<i style="background:#8e8e93;margin-left:8px"></i>other faces <i style="background:#0a84ff;margin-left:8px"></i>the person's points ` +
    `<i style="background:#ff9f0a;margin-left:8px"></i>where the head is told to look · the white cross: where it points now</div>`;
  const ages = [["faces", faces], ["person", bodies], ["focus", focus], ["aim", gaze]]
    .map(([n, x]) => `${n} ${x ? Math.round((t - x[0]) / 100) / 10 + " s ago" : "—"}`).join(" · ");
  setHtml("followt", `<div style="font-size:14px;margin-bottom:6px">${verdict}</div>` +
    lines.map(l => `<div class="kv">${l}</div>`).join("") +
    `<div class="kv q">${fs.length} face${fs.length === 1 ? "" : "s"} in view · ${ages}</div>` +
    `<div class="kv q">the picture: ${frame.at ? clock(frame.at) : "none"}</div>` + key);
}

// -- all that happened, as pai-world tells it: the newest first ------------------------------------------------------------
function renderHappened(t){
  const list = M.happened.filter(e => e.came <= t), key = list.length + "/" + (list.length && list[list.length - 1].n), el = $("happened");
  if (!list.length || el.dataset.h === key) return;
  el.dataset.h = key; el.classList.remove("q"); el.replaceChildren(...list.reverse().map(happenedRow));
}

// -- the conversation: each line heard and whether it was for the robot, and each line it said. A line opens its moment -----
const OUT = {did: "ok", dropped: "warn", failed: "bad", cut: "warn"};
function renderTalk(t){
  const from = t - WINDOW_MS, rows = [], within = at => at > from && at <= t;
  for (const [id, l] of M.lines){
    const x = M.heard(id, words.items), typed = typedHere.find(y => y.line === id);
    if (!l.line || !within(x.at)) continue;
    rows.push([x.at, h("div", {class: "c" + (x.called ? "" : " q") + (typed || x.why === "typed" ? " typed" : "")}, go({open: "line", id}, "“" + (x.text || (typed && typed.text) || "words not kept") + "”"),
      h("span", {class: "w"}, `${clock(x.at)}, ${x.called ? "for it: " + (WHY_FOR[x.why] || plain(x.why)) : "not for it"}`))]);
  }
  const lines = M.all("voice/line").filter(x => within(x[0])).map(([at, b]) => ({at, text: b.text, cut: b.cut}));
  for (const x of lines.length ? lines : words.items.filter(w => w.kind === "said" && within(w.at)))
    rows.push([x.at, h("div", {class: "c said"}, "“" + x.text + "”", h("span", {class: "w"}, `${clock(x.at)}, it said${x.cut ? ", cut short" : ""}`))]);
  for (const x of typedHere) if (x.why && within(x.at)) rows.push([x.at, h("div", {class: "c typed"}, "“" + x.text + "”", h("span", {class: "w bad"}, `${clock(x.at)}, not sent: ${x.why}`))]);
  if (!rows.length) return;
  rows.sort((a, b) => a[0] - b[0]);
  const el = $("talk"), key = rows.map(r => r[1].textContent).join("|");
  if (el.dataset.h === key) return;
  const atEnd = !el.dataset.h || el.scrollHeight - el.scrollTop - el.clientHeight < 30;
  el.dataset.h = key; el.classList.remove("q"); el.replaceChildren(...rows.map(r => r[1]));
  if (atEnd) el.scrollTop = el.scrollHeight;
}
$("sayform").addEventListener("submit", async e => {
  e.preventDefault();
  const text = $("saytext").value.trim();
  if (!text) return;
  $("saysend").disabled = true;
  $("sayout").className = "q"; $("sayout").textContent = "sending…";
  let out = {};
  try {
    const r = await fetch("/say", {method: "POST", headers: {"Content-Type": "application/json", "X-Robot-Monitor": "1"}, body: JSON.stringify({text})});
    out = await r.json();
  } catch { out = {error: "no answer from this server"}; }
  $("saysend").disabled = false;
  const at = Date.now() - skew, why = out.accepted ? null : out.why || out.error || "?";
  typedHere.push({at, text, line: out.accepted ? out.line || "sent" : null, why, request: out.request == null ? null : out.request});
  if (out.accepted) $("saytext").value = "";
  $("sayout").className = why ? "bad" : "q"; $("sayout").textContent = why ? "not sent: " + why : "";
  follow();
});

// -- the agents' jobs: who had it, what it did in its order, and how long each thing took ------------------------------------
const FOR = {spoken: "asked aloud", skill_task: "for a skill", make: "making a skill", new: "on a computer", reply: "on a computer, an answer"};
function renderJobs(t){
  const {jobs, untold} = M.jobs(t), s = ms => ms == null ? "…" : (ms / 1000).toFixed(1) + " s";
  if (!jobs.length && !untold.length) return;
  const did = d => `<span class="${d.good ? "" : "bad"}">${esc(d.what)}${d.good ? "" : " (" + esc(plain(d.outcome || "not taken")) + ")"}</span> <span class="mono q">${s(d.ms)}</span>`;
  const how = j => j.end == null ? `<span class="q">at it</span>` : `<span class="${["answered", "done"].includes(j.outcome) ? "ok" : "bad"}">${esc(plain(j.outcome))}</span>`;
  setHtml("jobs", `<table><thead><tr><th>Handed over</th><th>Agent</th><th>For</th><th>Took</th><th>End</th><th>What it did</th></tr></thead><tbody>` +
    jobs.map(j => `<tr><td class="mono">${esc(clock(j.from))}</td><td>${esc(j.engine || "?")}</td><td>${esc(FOR[j.made_for] || j.made_for || "")}</td>` +
      `<td class="mono">${s((j.end == null ? t : j.end) - j.from)}</td><td>${how(j)}</td><td>${j.did.map(did).join(", ") || `<span class="q">nothing yet</span>`}</td></tr>`).join("") + `</tbody></table>` +
    (untold.length ? `<h3>In no job, or in one of several</h3><p>${untold.map(d => `<span class="mono q">${esc(clock(d.from))}</span> ` + did(d)).join(", ")}</p>` : ""));
}

// -- every step in a table, cut ones too: click one to open it -----------------------------------------------------------
function renderRest(t){
  const all = M.thoughts().filter(x => x[0] <= t && x[0] > t - WINDOW_MS);
  if (!all.length) return;
  const ended = M.steps().filter(s => s.end <= t && s.end > t - WINDOW_MS);
  const took = median(ended.filter(s => s.took != null && !s.ended).map(s => s.took));
  const how = {};
  for (const s of ended) if (s.ended) how[s.ended.how] = (how[s.ended.how] || 0) + 1;
  let rest = 0, alone = 0, aloneActs = {};
  for (const [at, b] of all){
    const acts = b.actions || [];
    if (!acts.length){ rest++; continue; }
    const ws = M.latest("world/state", at);
    const nobody = ws && ws[1].state && ws[1].state.people_in_view === 0;
    if (nobody){ alone++; for (const a of acts) aloneActs[a.kind] = (aloneActs[a.kind] || 0) + 1; }
  }
  const pct = Math.round(rest / all.length * 100);
  const kinds = Object.entries(aloneActs).sort((a, b) => b[1] - a[1]).map(([k, n]) => `${n} ${esc(k)}`).join(", ");
  const html = `<span>last 10 min:</span> <b>${all.length}</b> steps, <b class="${pct >= 90 ? "ok" : "warn"}">${pct}%</b> ended in rest` +
    (took != null ? ` · <span>median</span> <b>${took} ms</b>` : "") +
    Object.entries(how).map(([k, n]) => ` · <b class="warn">${n}</b> ${esc(k)}`).join("") +
    ` · <span>steps that acted with nobody in view:</span> <b>${alone}</b>${kinds ? ` <span class="q">(${kinds})</span>` : ""}`;
  setHtml("rest", html);
}

function renderSteps(t){
  const rows = M.steps().filter(s => s.at <= t).slice(-200).reverse();
  setHtml("steps", rows.length ? `<table><thead><tr><th>Step</th><th>When</th><th>Why it began</th><th>Took</th><th>How it ended</th><th>Feeling</th><th>What it did, and how that went</th></tr></thead><tbody>` + rows.map(s => {
    const b = s.body, end = s.ended || (M.ends.get(s.id) || {}).tend;
    return `<tr><td><button class="go" data-step="${esc(s.id)}" title="${esc(s.id)}">${esc(s.number)}</button></td><td class="mono">${esc(clock(s.at))}</td><td>${b ? esc(M.cause(b.cause, b.cause_id).text) : ""}</td>` +
      `<td class="mono">${s.took != null ? esc(span(s.took)) : ""}</td><td>${end ? `<span class="warn">${esc(plain(end.how))}${end.why ? ", " + esc(plain(end.why)) : ""}</span>` : "done"}</td><td>${b && b.felt ? esc(plain(b.felt.kind)) : ""}</td>` +
      `<td>${s.acts.map(a => { const o = a.outcome, turn = a.turns[a.turns.length - 1]; return `${esc(a.kind)}: ${esc(plain(a.what))} <span class="${o ? OUT[o.outcome] || "" : "q"}">${o ? esc(o.outcome) + (o.why ? ", " + esc(plain(o.why)) : "") : a.choice ? esc(plain(a.choice.how)) : turn ? esc(turn.turn) : "no word"}</span>`; }).join("<br>") || `<span class="q">nothing</span>`}</td></tr>`;
  }).join("") + `</tbody></table>` : "");
}
$("steps").addEventListener("click", e => { const b = e.target.closest("[data-step]"); if (b){ open("step", b.dataset.step); scrollTo({top: 0}); } });

// -- the last 10 minutes in numbers ---------------------------------------------------------------------------------------
const RANK = {app: 2, attention: 3, talk: 4, thought: 5, expression: 6};
const RANK_NAME = {2: "the SDK", 3: "turning to you", 4: "speaking", 5: "the brain's moves", 6: "breathing"};
function renderAct(t){
  const turns = (M.topics.get("act/turns") || []).filter(x => x[0] <= t && x[0] > t - WINDOW_MS);
  const asks = (M.topics.get("act/request") || []).filter(x => x[0] <= t && x[0] > t - WINDOW_MS);
  if (!turns.length && !asks.length) return;
  const rows = {};
  for (const [, b] of asks){ const r = rows[b.from] = rows[b.from] || {asked: 0, given: 0, follows: 0, waits: 0, passed: 0, why: {}}; r.asked++; }
  for (const [, b] of turns){
    const r = rows[b.from] = rows[b.from] || {asked: 0, given: 0, follows: 0, waits: 0, passed: 0, why: {}};
    if (b.turn in r) r[b.turn]++;
    if (b.turn === "passed" && b.why) r.why[b.why] = (r.why[b.why] || 0) + 1;
  }
  const body = Object.entries(rows).sort((a, b) => (RANK[a[0]] || 9) - (RANK[b[0]] || 9)).map(([from, r]) =>
    `<tr><td class="mono">${esc(RANK[from] || "?")}</td><td>${esc(from)} <span class="q">${esc(RANK_NAME[RANK[from]] || "")}</span></td>` +
    `<td class="mono">${r.asked}</td><td class="mono ok">${r.given}</td><td class="mono">${r.follows + r.waits}</td><td class="mono warn">${r.passed}</td>` +
    `<td class="mono q">${esc(Object.entries(r.why).sort((a, b) => b[1] - a[1]).map(([w, n]) => n + " " + w).join(", "))}</td></tr>`).join("");
  const html = `<table><thead><tr><th>Rank</th><th>From</th><th>Asked</th><th>Given</th><th>Waiting</th><th>Passed</th><th>Why passed</th></tr></thead><tbody>${body}</tbody></table>`;
  setHtml("act", html);
}
const DEG = 180 / Math.PI;
const norm = s => String(s || "").toLowerCase().replace(/[^a-z0-9 ]+/g, "").replace(/\s+/g, " ").trim();
function renderBody(t){
  const from10 = t - WINDOW_MS, from1 = t - 60000;
  const moves = M.over.filter(x => x[0] <= t && x[0] > from10 && x[1].who === "body");
  const kinds = {};
  for (const [at, b] of moves){
    const k = kinds[b.what] = kinds[b.what] || {n10: 0, n1: 0, did: 0, ms: []};
    k.n10++; if (at > from1) k.n1++;
    if (b.outcome === "did") k.did++;
    if (typeof b.took_ms === "number") k.ms.push(b.took_ms);
  }
  const med = a => a.length ? a.slice().sort((x, y) => x - y)[a.length >> 1] : null;
  const moveRows = Object.entries(kinds).sort((a, b) => b[1].n10 - a[1].n10).map(([w, k]) =>
    `<tr><td>${esc(w)}</td><td class="mono">${k.n1}</td><td class="mono">${k.n10}</td><td class="mono">${k.did}</td><td class="mono q">${med(k.ms) != null ? med(k.ms) + " ms" : ""}</td></tr>`).join("");
  const n1 = moves.filter(x => x[0] > from1).length;
  // looks in a row: the stream's body actions, in order; the same move with the same settings again is a repeat
  const asks = [];
  for (const [at, b] of M.thoughts()){
    if (at > t || at <= from10) continue;
    for (const a of b.actions || []) if (a.kind === "body") asks.push(a.what + " " + JSON.stringify(a.args || {}));
  }
  let run = 0, longest = 0, prev = null;
  for (const k of asks){ run = k === prev ? run + 1 : 1; prev = k; longest = Math.max(longest, run); }
  // each joint's range used, from body/joint_states (radians)
  const ranges = {};
  for (const [at, b] of (M.topics.get("body/joint_states") || [])){
    if (at > t || at <= from10 || !Array.isArray(b.name)) continue;
    b.name.forEach((n, i) => {
      const v = Array.isArray(b.position) ? b.position[i] : null;
      if (typeof v !== "number") return;
      const r = ranges[n] = ranges[n] || [Infinity, -Infinity];
      r[0] = Math.min(r[0], v * DEG); r[1] = Math.max(r[1], v * DEG);
    });
  }
  const jointRows = Object.entries(ranges).map(([n, [lo, hi]]) =>
    `<tr><td class="mono">${esc(n)}</td><td class="mono">${lo.toFixed(0)}°</td><td class="mono">${hi.toFixed(0)}°</td><td class="mono">${(hi - lo).toFixed(0)}°</td></tr>`).join("");
  // the warmest servo, from the body's diagnostics (warmest_joint, warmest_reading)
  // (each `diagnostics` message is one program's Diagnostic: the newest that carries warmest_joint is the body's)
  let warm = null;
  const diags = M.topics.get("diagnostics") || [];
  for (let i = diags.length - 1; i >= 0 && !warm; i--){
    if (diags[i][0] > t) continue;
    const kv = Object.fromEntries(((diags[i][1] || {}).values || []).map(x => [x.key, x.value]));
    if (kv.warmest_joint) warm = {joint: kv.warmest_joint, reading: kv.warmest_reading};
  }
  // the lamp's own lines: the stream's talks that answer no one; the same words again are marked
  const own = [];
  for (const [at, b] of M.thoughts()){
    if (at > t || at <= from10) continue;
    for (const a of b.actions || []) if (a.kind === "talk" && !a.answers) own.push([at, a.what]);
  }
  const seen = {};
  own.forEach(([, w]) => { seen[norm(w)] = (seen[norm(w)] || 0) + 1; });
  const repeats = Object.values(seen).filter(n => n > 1).reduce((a, n) => a + n - 1, 0);
  const ownRows = own.slice(-10).reverse().map(([at, w]) =>
    `<div class="citem"><span class="mono q">${esc(clock(at))}</span> ${esc(w)}${seen[norm(w)] > 1 ? ` <span class="warn">said ${seen[norm(w)]}× in 10 min</span>` : ""}</div>`).join("");
  if (!moves.length && !own.length && !jointRows) return;
  const html =
    `<div class="kv"><span>moves:</span> <b>${n1}</b> in the last minute, ${moves.length} in 10 · <span>same move again in a row:</span> <b>${longest > 1 ? longest + " at most" : "none"}</b>` +
    (warm ? ` · <span>warmest servo:</span> <b>${esc(warm.joint || "?")}</b> ${esc(warm.reading || "")}` : "") + `</div>` +
    `<table style="margin-top:6px"><thead><tr><th>Move</th><th>1 min</th><th>10 min</th><th>Did</th><th>Median</th></tr></thead><tbody>${moveRows || `<tr><td colspan="5" class="q">no move</td></tr>`}</tbody></table>` +
    (jointRows ? `<table style="margin-top:8px"><thead><tr><th>Joint</th><th>Lowest</th><th>Highest</th><th>Range used, 10 min</th></tr></thead><tbody>${jointRows}</tbody></table>` : "") +
    `<h4 style="margin:10px 0 4px;font:600 10.5px var(--sans);text-transform:uppercase;color:var(--grey)">Its own lines, 10 min: ${own.length}, ${repeats} repeated</h4>` +
    (ownRows || `<div class="q">none</div>`);
  setHtml("body", html);
}

const ASKING = /\?|^(ask|find out|wonder)\b/i;
function renderCurious(t){
  const steps = M.thoughts().filter(x => x[0] <= t);
  const noticed = [], asked = [], learned = [];
  let lastSeeing = null;
  for (const [at, b] of steps){
    const seeing = b.answers && b.answers.seeing;
    if (seeing && seeing !== lastSeeing){ lastSeeing = seeing; noticed.push([at, seeing]); }
    for (const a of b.actions || []){
      if (a.kind === "note") learned.push([at, a.what]);
      else if (a.kind === "talk" && !a.answers) asked.push([at, (ASKING.test(a.what) ? "" : "said: ") + a.what]);
    }
  }
  const col = (title, xs) => `<div><h4>${title} <span class="q">${xs.length}</span></h4>` +
    (xs.slice(-8).reverse().map(([at, w]) => `<div class="citem"><span class="mono q">${esc(clock(at))}</span> ${esc(w)}</div>`).join("") || `<div class="q">none</div>`) + `</div>`;
  if (!steps.length) return;
  const html = `<div class="ccols">${col("Noticed", noticed)}${col("Asked", asked)}${col("Learned", learned)}</div>`;
  setHtml("curious", html);
}

const median = xs => { if (!xs.length) return null; const v = [...xs].sort((a, b) => a - b); return v[Math.floor(v.length / 2)]; };
function chk(name, value, detail, good){
  const cls = good == null ? "" : (good ? "ok" : "bad");
  return `<div class="chk ${cls}"><span>${esc(name)}</span><b>${esc(value)}</b><span>${detail}</span></div>`;
}
// When the lamp began to answer after a call: pai-talk's turn given by pai-act, the voice's outcome less its time,
// or the voice journal's first answer audio, whichever comes first.
function answerAfter(t0, until){
  const c = [];
  for (const [at, b] of M.topics.get("act/turns") || []) if (at > t0 && at <= until && b.from === "talk" && b.turn === "given"){ c.push(at); break; }
  for (const [at, b] of M.over) if (at > t0 && at <= until && b.who === "voice"){ c.push(at - (b.took_ms || 0)); break; }
  for (const [at, ev] of M.journal) if (at > t0 && at <= until && ev.k === "first"){ c.push(at); break; }
  const ok = c.filter(x => x > t0);
  return ok.length ? Math.min(...ok) : null;
}
function stopAfter(t0, until){
  const c = [];
  for (const [at, b] of M.topics.get("gate/hold") || []) if (at >= t0 && at <= until && (b.scopes || []).length){ c.push(at); break; }
  for (const [at, b] of M.over) if (at >= t0 && at <= until && b.outcome === "cut"){ c.push(at); break; }
  return c.length ? Math.min(...c) : null;
}
function renderBar(t){
  const from = t - WINDOW_MS, out = [];
  // "Hey Lamp" answered within 3 s
  const calls = (M.topics.get("name/heard") || []).filter(x => x[0] > from && x[0] <= t && (x[1].score || 0) >= 0.9);
  const callMs = [], missed = [];
  let lastCall = -1e15;
  for (const [at] of calls){
    if (at - lastCall < 4000) continue;            // one call heard as several pieces
    lastCall = at;
    if (t - at < 3000) continue;                   // too new to judge
    const a = answerAfter(at, at + 10000);
    if (a == null) missed.push(at); else callMs.push(a - at);
  }
  const n = callMs.length + missed.length;
  const in3 = callMs.filter(x => x <= 3000).length;
  out.push(chk("\"Hey Lamp\" answered ≤ 3 s", n ? `${in3}/${n}` : "no call",
    n ? `median ${median(callMs) != null ? (median(callMs) / 1000).toFixed(1) + " s" : "—"}${missed.length ? ` · ${missed.length} unanswered` : ""}` : "in the last 10 min",
    n ? in3 === n : null));
  // stop within 1 s
  const stops = (M.topics.get("stop/heard") || []).filter(x => x[0] > from && x[0] <= t - 1000);
  const stopMs = [];
  let lastStop = -1e15, unstopped = 0;
  for (const [at] of stops){
    if (at - lastStop < 2000) continue;
    lastStop = at;
    const s2 = stopAfter(at, at + 5000);
    if (s2 == null) unstopped++; else stopMs.push(s2 - at);
  }
  const ns = stopMs.length + unstopped, in1 = stopMs.filter(x => x <= 1000).length;
  out.push(chk("Stop ≤ 1 s", ns ? `${in1}/${ns}` : "no stop",
    ns ? `median ${median(stopMs) != null ? median(stopMs) + " ms" : "—"} to the gate's hold or a cut${unstopped ? ` · ${unstopped} with neither` : ""}` : "in the last 10 min",
    ns ? in1 === ns : null));
  // steps: rest share and cut share
  const steps = M.thoughts().filter(x => x[0] > from && x[0] <= t);
  const rest = steps.filter(([, b]) => !(b.actions || []).length).length;
  const restPct = steps.length ? Math.round(rest / steps.length * 100) : null;
  out.push(chk("Rest when nothing is new ≥ 90%", restPct == null ? "no step" : restPct + "%",
    `${rest} of ${steps.length} steps ended in rest`, restPct == null ? null : restPct >= 90));
  const over = M.steps().filter(s => s.end > from && s.end <= t), ended = over.length;
  const cut = over.filter(s => s.ended && s.ended.how === "cut").length;
  const cutPct = ended ? Math.round(cut / ended * 100) : null;
  out.push(chk("Steps cut < 10%", cutPct == null ? "no step" : cutPct + "%",
    `${cut} cut of ${ended}`, cutPct == null ? null : cutPct < 10));
  // restarts: each service's count now against the first this server saw, and in the last 10 minutes
  const u = unitsAt(t);
  if (u){
    const base = units[0][1], now2 = u[1];
    const sinceStart = [], inWindow = [], down = [];
    for (const [name, [a, , nr, pid]] of Object.entries(now2.units || {})){
      const short = name.replace(/\.service$/, "");
      if (isInteger(nr) && isInteger((now2.nr0 || {})[name]) && nr > now2.nr0[name]) sinceStart.push(`${short} ${nr - now2.nr0[name]}`);
      const b0 = (base.units || {})[name];
      // a restart: systemd's count went up, or the main process changed (a manual restart or a switch counts too)
      if (b0 && ((isInteger(nr) && isInteger(b0[2]) && nr > b0[2]) || (pid && b0[3] && pid !== b0[3]))) inWindow.push(short);
      if (a === "failed") down.push(short);
    }
    const mins = Math.round((t - (now2.since || t)) / 60000);
    out.push(chk("Restarts", inWindow.length ? `${inWindow.length} in 10 min` : (sinceStart.length ? `${sinceStart.length} since` : "none"),
      `${inWindow.length ? esc(inWindow.join(", ")) + " in 10 min · " : ""}${sinceStart.length ? esc(sinceStart.join(", ")) : "no automatic restart"} in ${mins} min watched${down.length ? ` · <b class="bad">failed: ${esc(down.join(", "))}</b>` : ""}`,
      !inWindow.length && !down.length && !sinceStart.length));
  }
  setHtml("bar", out.join(""));
}
const isInteger = Number.isInteger;


// -- drawn only while open --------------------------------------------------------------------------------------------------
let drawn = 0;
function renderSections(t, force){
  if (isOpen("d-record")) renderRecord();
  if (!M.newest || (!force && Date.now() - drawn < 400)) return;       // a section need not be faster than the eye
  drawn = Date.now();
  if (isOpen("d-flow")) renderFlow(t);
  if (isOpen("d-senses")){ renderSenses(t); renderFollow(t); }
  if (isOpen("d-happened")) renderHappened(t);
  if (isOpen("d-talk")) renderTalk(t);
  if (isOpen("d-steps")){ renderRest(t); renderSteps(t); }
  if (isOpen("d-jobs")) renderJobs(t);
  if (isOpen("d-numbers")){ renderBar(t); renderAct(t); renderBody(t); renderCurious(t); }
}
window.renderSections = renderSections;
document.querySelectorAll("#more > details").forEach(d => d.addEventListener("toggle", () => {
  if (d.id === "d-senses"){ if (d.open) Media.mount({camera: $("camera"), audio: $("audio")}); else Media.unmount(); }
  if (d.id === "d-record" && !d.open){ if (past){ recordOf = ""; $("record").replaceChildren(); } else letGoOfRecord(); }
  if (d.open) renderSections(now(), true);
}));
