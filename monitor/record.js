// record.js: the day's record of the open moment (contract 0.124), whole: what the model was given, all it answered, and
// what came of it. It is asked for only while this section is open and a person holds a moment open, one thing at a time.
// It is let go of on a forget, when the moment closes, and when the robot can't be heard, since a forget couldn't be either.
"use strict";
const WHY_NOT = {
  forget: "Something is being forgotten on the robot, and the record goes with it.", no_record: "This robot keeps no record: its build is from before contract 0.124.",
  not_there: "The record has nothing of this moment.", too_much: "That hour's record is too long to read.",
  held: "Someone else is testing on this robot.", not_live: "The robot can't be heard now.", busy: "One at a time.", failed: "The record couldn't be read.",
};
const WITHHELD = { care: "Its words are left out: they are of a care turn, or told of one.", forgot: "Its words are left out: they are from before something was forgotten.", restart: "Its words are left out: it began before pai-memory did." };
let recordOf = "", recordTurn = 0, pastTurn = 0;         // recordOf: what is shown

function leavePast() { pastTurn++; past = null; }
function letGoOfRecord(words) { recordTurn++; recordOf = ""; if (past) past = { why: "It was let go of: something was forgotten, or the robot couldn't be heard." }; pastTurn++; $("record").replaceChildren(words || ""); }
function wordsOf(value, parts) {
  // One thing that happened is named as a long text is, and shown where it stood.
  if (value && typeof value === "object" && Object.keys(value).length === 1 && typeof value.part === "string") return (parts[value.part] || "").startsWith('{"') ? wordsOf(JSON.parse(parts[value.part]), parts) : value.part in parts ? h("details", { class: "raw" }, h("summary", {}, `a long text it is given each time, ${parts[value.part].length} characters`), h("pre", {}, parts[value.part])) : "a long text, not found";
  if (Array.isArray(value) && value.some(v => v && typeof v === "object")) return value.map(v => h("div", { class: "one" }, wordsOf(v, parts)));
  if (value && typeof value === "object" && !Array.isArray(value)) return Object.entries(value).map(([k, v]) => h("div", {}, h("b", {}, plain(k) + ": "), wordsOf(v, parts)));
  return typeof value === "string" ? (value.length < 80 && !value.includes("\n") ? value : h("pre", {}, value)) : JSON.stringify(value);
}
function recordRow(row, parts) {
  const facts = Object.entries(row.facts || {}).filter(([, v]) => v != null && v !== "");
  return h("div", { class: "row" },
    h("div", {}, h("b", {}, plain(row.what)), h("span", { class: "q", title: row.id }, `  ${plain(row.by)}, ${clock(row.at_ms)}`)),
    facts.length ? h("div", { class: "q" }, facts.map(([k, v]) => `${plain(k)}: ${typeof v === "object" ? JSON.stringify(v) : v}`).join(", ")) : "",
    row.withheld ? h("div", { class: "warn" }, WITHHELD[row.withheld] || "Its words are left out: " + plain(row.withheld)) : "",
    row.too_long ? h("div", { class: "warn" }, "Its words are too long to show here.") : "",
    Object.entries(row.words || {}).map(([k, v]) => h("div", {}, h("b", {}, plain(k)), h("div", {}, wordsOf(v, parts)))));
}
async function readRecord(ask) {
  try {
    const r = await fetch("/record", { method: "POST", headers: { "Content-Type": "application/json", "X-Robot-Monitor": "1" }, body: JSON.stringify(ask) });
    return await r.json();
  } catch { return { why: "failed" }; }
}
// An older moment, in the same three columns: by its id, by its id and time, or the one nearest a time
async function openPast(ask) {
  hold(); leavePast();
  const turn = pastTurn;
  past = { why: ask.at_ms ? "Reading the day's record…" : "Looking through the day's record for it…" };
  render();
  const got = await readRecord(ask);
  if (turn !== pastTurn) return;                         // another moment, or a forget, since it was asked
  if (!got.rows) past = { why: WHY_NOT[got.why] || WHY_NOT.failed };
  else {
    const all = MomentsLib.recorded(got), id = [ask.id, got.id, ...got.rows.map(r => r.id)].find(i => i && all.kind(i));
    past = id ? { M: all, got, kind: all.kind(id), id } : { got, why: "The record has no thought, line or act of this moment, only the rows below, in “The day's record”." };
  }
  render();
}
async function askRecord(ask) {
  const turn = ++recordTurn;
  $("record").replaceChildren("Reading…");
  const got = await readRecord(ask);
  if (turn === recordTurn) showRecord(got);              // else another moment, or a forget, since it was asked
}
function showRecord(got) {
  if (!got.rows) return $("record").replaceChildren(WHY_NOT[got.why] || WHY_NOT.failed);
  const go = (at, words) => at ? h("button", { onclick: () => seek(at) }, words) : "";
  $("record").replaceChildren(h("p", {}, go(got.before_ms, "the one before"), " ", go(got.after_ms, "the one after"), h("span", { class: "q" }, `  ${got.rows.length} rows, from ${clock(got.rows[0].at_ms)}`)), ...got.rows.map(r => recordRow(r, got.parts)));
}
function seek(at) { noLink(); openPast({ at_ms: at }); }
function renderRecord() {
  if (past) {
    const key = past.got ? past.got.id + "@" + past.got.rows[0].at_ms : past.why;
    if (key !== recordOf) { recordTurn++; recordOf = key; if (past.got) showRecord(past.got); else $("record").replaceChildren(past.why); }
    return;
  }
  const ask = live ? null : (opened && { id: opened.act || opened.id, at_ms: Math.round(opened.at) }), key = JSON.stringify(ask);
  if (key === recordOf) return;
  if (!ask) { letGoOfRecord("Open a moment, or give a time, to read its record."); recordOf = key; return; }
  recordOf = key;
  askRecord(ask);
}
$("recordform").onsubmit = e => {
  e.preventDefault();
  const m = /^(\d{1,2}):(\d{2})(?::(\d{2}))?$/.exec($("recordat").value.trim());
  if (!m || +m[1] > 23 || +m[2] > 59 || +(m[3] || 0) > 59) return;
  const older = !M.newest && past && past.got, last = M.newest || (older ? past.got.rows[0].at_ms : Date.now() - skew), day = new Date(last); day.setHours(+m[1], +m[2], +(m[3] || 0), 0);
  if (!older && +day > last) day.setDate(day.getDate() - 1);   // the record is a day long: a later time is yesterday's
  seek(+day);
};
