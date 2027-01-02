// node monitor/sent-test.js: a question to the model, taken apart (sent.js), and where each piece comes from (sources.js), on made-up text.
"use strict";
const assert = require("node:assert"), test = require("node:test"), fs = require("node:fs"), path = require("node:path");
const { questions, question, tags, kindOf } = require("./sent.js"), { PAGES, PAGES_OF } = require("./sources.js");
const T = 1766460000000, RUN = "e8-321";
const ask = (id, at, messages, facts, more) => Object.assign({ id, what: "asked", by: "stream", at_ms: T + at, at_us: at * 1000 + 5e9, facts: Object.assign({ cause: "clock", round: 1, model: "qwen/qwen4 (llm)" }, facts), words: { messages } }, more);
const system = "You are Lamp: a desk lamp.\nThe person you live with wrote in the app how they would like you to be, in their own words: \"calm\".\nYou think all day in short steps.\n\nWhat they asked of you, until they take it back.\n- no jokes\n\nAt every step, answer with exactly this record and nothing else.\n- act: one of your acts\n\nYour acts, by name, and what each shows:\nnod: yes\n\nYour page of what was, from 12:31 on Tuesday 22 December 2026 to 13:59 on Tuesday 22 December 2026:\nA boat was drawn.";
const past = "Your time so far, oldest first:\nAt 14:00 on Tuesday 22 December 2026:\n  - they said to you: \"hello\"";
const picture = '{"people_in_view":1,"air":{"co2_ppm":500},"heard":{"spoke_ms_ago":%},"room":"quiet"}';
const moment = (o) => `A new moment (clock).
It is 14:0${o.minute || 5} on Tuesday 22 December 2026.
The picture: ${picture.replaceAll("%", o.spoke || 9000)}
In view (f1): Robin, the person you live with, for ${o.here || 60} s.
Your body: standing, ${o.up || 80}% up, for ${o.stood || 40} s.
A sentence of a newer build.
Heard since the last moment:
  - 3 s ago: 1: {"line":"0a1b-line-7","words":"Is it raining?","said_to":"said to you"}
Your camera's last 2 pictures are attached, oldest first; the last is the newest (0 s ago).
What has happened since, oldest first:
  - ${o.did || 2} s ago, your act: nod (did)${o.more || ""}
`;
const parts = { sys: system, past, last: "At 14:04 on Tuesday 22 December 2026:\n  - arrived" };
const messages = text => [{ role: "system", content: { part: "sys" } }, { role: "user", content: { part: "past" } }, { role: "user", content: { part: "last" } }, { role: "user", content: text }];
const row = (q, name) => q.parts.find(p => p.moment).moment.rows.find(r => r.name === name);

test("the pieces put together are what was sent, and every letter has its sum", () => {
  const q = question(ask(RUN, 0, messages(moment({})), { pictures: [4.7e9, 5e9 - 40000] }), null, parts);
  assert.equal(q.parts.flatMap(p => p.pieces).map(x => x.text).join(""), q.messages.map(m => m.text).join(""));
  assert.equal(q.sums.world + q.sums.not + q.sums.ours + q.sums.unknown, q.letters);
  assert.deepEqual(q.parts.map(p => [p.number, p.name, p.span, p.messages]), [[1, "How to think and answer", "", [1]], [2, "What was earlier", "12:31 to 13:59", [1]], [3, "Its time so far", "14:00 to 14:04", [2, 3]], [4, "This moment", "", [4]]]);
  assert.deepEqual(q.parts[3].pictures.map(p => [p.ms, p.what]), [[300000, ""], [40, "the newest"]]);
});

test("each piece says where it comes from, and a line nobody knows says that", () => {
  const q = question(ask(RUN, 0, messages(moment({}))), null, parts), of = name => row(q, name).from;
  assert.deepEqual(q.parts[0].pieces.map(p => p.from), ["ours", "setup/character", "ours", "memory/page (asked)", "ours", "act/library"]);
  assert.equal(of("its body"), "state.self.posture"); assert.equal(of("in view"), "state.people + memory/people/<person>"); assert.equal(of("?"), null);
  assert.deepEqual(tags(of("in view")).map(t => [t.is, t.text]), [["world", "world/state.people"], ["not", "memory/people/<person>"]]);
  assert.deepEqual(tags(null), [{ is: "unknown", text: "source not known" }]);
  assert.equal(q.sums.unknown, "A sentence of a newer build.\n".length);
  assert.equal(row(q, "?").group, "Not known");
  const [heard, happened] = q.parts[3].moment.lists;
  assert.equal(heard.rows[0].from, "~hearing/line + ~call/verdict"); assert.equal(happened.rows[0].from, "~act/progress");
  assert.equal(tags(happened.rows[0].from)[0].also, true);                    // world/state has it too
  assert.deepEqual(q.parts[3].moment.fields.rows.map(f => [f.name, f.group, f.from]), [["people in view", "People", "state.people_in_view"], ["air", "Air and light", "state.air"], ["heard", "Room", "state.heard"], ["room", "Room", "state.room"]]);
});

test("a heard line shows its words, and its id stands beside", () => {
  const { heardIn } = require("./sent.js"), r = question(ask(RUN, 0, messages(moment({}))), null, parts).parts[3].moment.lists[0].rows[0];
  assert.equal(r.number, "1");
  assert.deepEqual(heardIn(r.said), { quote: "Is it raining?", about: ["said to you"], line: "0a1b-line-7" });
});

test("what is new is what was not in the last question, and time that passed is not news", () => {
  const was = ask("e8-320", -10000, messages(moment({}))), now = o => question(ask(RUN, 0, messages(moment(o))), was, parts), fresh = q => q.parts[3].moment;
  const later = now({ minute: 6, spoke: 19000, here: 70, stood: 50, did: 12 });
  assert.deepEqual(later.parts.slice(0, 3).map(p => p.beside.same), [true, true, true]);
  assert.deepEqual(fresh(later).rows.filter(r => r.fresh).map(r => r.name), []);
  assert.deepEqual(fresh(later).lists[1].rows.map(r => r.fresh), [false]);                              // the same nod, ten seconds older
  assert.ok(!fresh(later).fields.rows.some(f => f.values.some(v => v.fresh) || f.ages.some(a => a.fresh)));
  const other = now({ minute: 6, spoke: 1000, here: 70, stood: 2, up: 90, did: 2, more: "\n  - 1 s ago, arrived" });
  assert.deepEqual(fresh(other).rows.filter(r => r.fresh).map(r => r.name), ["its body"]);
  assert.deepEqual(fresh(other).lists[1].rows.map(r => r.fresh), [true, true]);                         // another nod, and who came
  assert.deepEqual(fresh(other).fields.rows.find(f => f.name === "heard").ages.map(a => a.fresh), [true]);     // somebody spoke since
  assert.ok(question(ask(RUN, 0, messages(moment({}))), null, parts).parts.every(p => p.beside === null));     // nothing to compare with
});

test("a part that grew says how much is new, and that it stands at the end", () => {
  // As it goes on: what was the newest message joins the one before it, and another stands in its place
  const entry = "At 14:05 on Tuesday 22 December 2026:\n  - you said: \"yes\"", next = messages(moment({})), was = ask("e8-320", -5000, messages(moment({})));
  const more = Object.assign({ grown: past + "\n" + parts.last, entry, early: past.replace("first:\n", "first:\nAt 13:59 on Tuesday 22 December 2026:\n  - left\n") }, parts);
  next[1] = { role: "user", content: { part: "grown" } }; next[2] = { role: "user", content: { part: "entry" } };
  const b = question(ask(RUN, 0, next), was, more).parts[2];
  assert.deepEqual([b.beside.same, b.beside.whole, b.beside.fresh, b.beside.end, [...b.beside.lines]], [false, false, entry.length, true, [5, 6]]);
  assert.equal(b.span, "14:00 to 14:05");
  next[1] = { role: "user", content: { part: "early" } }; next[2] = { role: "user", content: { part: "last" } };
  assert.equal(question(ask(RUN, 0, next), was, more).parts[2].beside.end, false);                       // it came before the rest
});

test("the record's own word on where it comes from goes before the table", () => {
  const text = moment({}), from = [{ from: "world/state.happened", letters: 60 }, { from: "memory/week", letters: text.length - 60 }];
  const q = question(ask(RUN, 0, messages(text), { from }), null, parts), m = q.parts[3].moment;
  assert.equal(m.rows[0].from, "world/state.happened"); assert.equal(row(q, "its body").from, "memory/week");
  assert.equal(q.sums.world, 60); assert.equal(q.sums.not >= text.length - 60, true);
  assert.equal(q.parts[0].pieces[1].from, "setup/character");                                          // it tells of the newest message alone
  assert.equal(q.sums.world + q.sums.not + q.sums.ours + q.sums.unknown, q.letters);
  const all = question(ask(RUN, 0, messages(text), { from: [{ from: "world/state", letters: q.letters - 100 }] }), null, parts);
  assert.equal(all.sums.world, q.letters - 100); assert.equal(all.sums.unknown, 100);
});

test("the small questions of a step come by kind and by time, each beside the last of its kind", () => {
  const small = (id, at, words) => ask(id, at, [{ role: "system", content: "You are a small robot lamp on someone's desk." }, { role: "user", content: words || "What you see now:" }], { cause: id.split("-").pop(), new: "another" });
  const got = { parts, rows: [ask(RUN, 0, messages(moment({}))), { id: RUN, what: "answered", by: "stream", at_ms: T + 900 }], last: [ask("e8-320", -5000, messages(moment({}))), small("e8-88-look", -9000)],
    beside: [small("e8-90-look", -100), small("e8-41-once", -3000), small("e8-89-look", -2000)] };
  const all = questions(got, RUN);
  assert.deepEqual(all.map(q => [q.id, q.name]), [[RUN, "Full thought"], ["e8-89-look", "Small look"], ["e8-90-look", "Small look"], ["e8-41-once", "Has it happened?"]]);
  assert.deepEqual(all.map(q => q.parts[0].beside && q.parts[0].beside.same), [true, true, true, null]);
  assert.equal(all[1].parts[1].moment.why.fresh, "the picture is another one");
  assert.deepEqual(["e8-321", "e8-41-fits", "77"].map(kindOf), ["thought", "fits", "thought"]);
  assert.deepEqual(questions({ parts: {}, rows: [], beside: [] }, RUN), []);
});

test("words that are left out are none, and a part that is gone says so", () => {
  const [q] = questions({ parts: {}, rows: [Object.assign(ask(RUN, 0, []), { words: {}, withheld: "care" })] }, RUN);
  assert.deepEqual([q.messages.length, q.withheld, q.parts.length], [0, "care", 0]);
  assert.equal(question(ask(RUN, 0, messages("A new moment (clock).")), null, {}).missing, true);
});

test("the first line of each of our own pages is known", () => {
  const folder = path.join(__dirname, "..", "os", "deploy", "robots", "lamp", "thought");
  if (!fs.existsSync(folder)) return;
  const rows = [...PAGES, ...PAGES_OF.fits, ...PAGES_OF.once];
  for (const name of ["character", "steps", "manners", "record", "fits", "fits-step", "once", "describe", "describe-again", "where", "where-again", "page"]) {
    const first = fs.readFileSync(path.join(folder, name + ".md"), "utf8").trim().split("\n")[0];
    assert.ok(rows.some(([re]) => re.test(first)), `${name}.md begins with other words now: mend its row in sources.js`);
  }
});

test("a source nobody has said is no second source", () => {
  const plain = question(ask(RUN, 0, messages("A new moment (clock).\nIt is quiet.")), null, {});
  const said = question(ask(RUN, 0, messages("A new moment (clock).\nIt is quiet."), { from: [{ from: "not said", letters: 99999 }] }), null, {});
  assert.deepEqual(said.sums, plain.sums);                       // the table tells, as where the record says nothing
  assert.equal(tags("ours, or a page not found in it")[0].is, "unknown");
});
