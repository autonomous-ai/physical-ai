// node monitor/moments-test.js: the robot's messages become the right moments (moments.js), on made-up ones.
"use strict";
const assert = require("node:assert"), test = require("node:test");
const { Moments, Words, recorded, written, tell, table } = require("./moments.js");
const T = 1766460000000, LESS = 1766000000000, us = t => (t - LESS) * 1000;
const answers = { seeing: "someone writes", thought: "I stay quiet" };
function made(items) { const m = new Moments(); m.add(["o", null, T, { unix_less_mono_ms: LESS }]); for (const i of items) m.add(i); return m; }
const msg = (topic, at, body) => ["m", topic, at, body, 1];
// An act's end as the lamp tells it (ActProgress::of)
const KIND = { voice: "speech", body: "move", light: "light", schedule: "timer", actions: "setting", skills: "skill", tasks: "work" }, STATUS = { did: "done", failed: "failed", cut: "stopped", dropped: "stopped" };
const over = (at, o) => { const { ask, who, outcome, ...rest } = o; return [msg("act/progress", at, Object.assign(rest, { id: ask, kind: KIND[who], status: STATUS[outcome] }, outcome === "dropped" ? { began: false } : {}))]; };
const step = (n, at, more) => msg("thought/step", at, Object.assign({ id: "e8-" + n, at_us: us(at - 1500), cause: "clock", answers, actions: [] }, more));

test("a step holds what it had, made and did, each act tied by its id", () => {
  const m = made([
    msg("world/state", T - 9000, { state: { muted: false }, people: [{ track: "t7", near: false, here_s: 60 }] }),
    step(1, T - 5000),
    msg("world/state", T - 3000, { state: { muted: false }, people: [{ track: "t7", near: true, here_s: 66 }] }),
    msg("world/events", T - 3000, { kind: "near" }), msg("world/events", T - 2900, { kind: "near" }),
    step(2, T, { seen_at_us: us(T - 1700), answers: { seeing: "they came close", thought: "I stay quiet" }, felt: { kind: "curious", since_us: us(T - 60000) },
      actions: [{ kind: "body", what: "lean", args: { to: "t7" } }, { kind: "talk", what: "ask about the drawing" }] }),
    msg("act/turns", T + 10, { id: "e8-2-0", turn: "waits" }), msg("act/turns", T + 20, { id: "e8-2-0", turn: "given" }),
    ...over(T + 800, { ask: "e8-2-0", who: "body", what: "lean", outcome: "did", took_ms: 700 }),
    msg("voice/line", T + 900, { ask: "e8-2-1", text: "What are you drawing?" }),
  ]);
  const o = m.open("step", "e8-2");
  assert.equal(o.number, "#2"); assert.equal(o.took, 1500); assert.equal(o.result, "spoke");
  assert.equal(o.had.seen, T - 1700);
  assert.deepEqual(o.had.events, [{ kind: "near", n: 2 }]);
  const person = o.had.facts.find(r => r.name === "person t7");
  assert.deepEqual(person.values.map(v => [v.name, v.text, v.changed]), [["near", "yes", true]]);
  assert.deepEqual(person.ages, [{ name: "here", ms: 66000 }]);
  assert.deepEqual(o.made.answers.map(a => [a.name, a.changed]), [["seeing", true], ["thought", false]]);
  assert.equal(o.made.felt.since, T - 60000);
  assert.deepEqual(o.came[0].turns.map(t => t.turn), ["waits", "given"]);
  assert.equal(o.came[0].outcome.outcome, "did"); assert.equal(o.came[1].said[0].text, "What are you drawing?");
});

test("a step's result is the worst of its acts, and a held one is no move", () => {
  const act = [{ kind: "body", what: "nod" }], one = (turn, went) => made([step(1, T, { actions: act }), msg("act/turns", T + 1, { id: "e8-1-0", turn }), ...(went ? over(T + 2, { ask: "e8-1-0", who: "body", outcome: went }) : [])]).steps()[0].result;
  assert.equal(one("given", "did"), "moved"); assert.equal(one("passed"), "held"); assert.equal(one("given", "failed"), "failed"); assert.equal(one("given", "dropped"), "held");
  assert.equal(made([step(1, T)]).steps()[0].result, "nothing");
  assert.equal(one("given"), "asked");                   // it moved only once the body says so
});

test("equal steps in a row are one, until one acts, says something new, or a line comes between", () => {
  const m = made([step(1, T), step(2, T + 3000), step(3, T + 6000), step(4, T + 9000, { answers: { seeing: "they left" } }), step(5, T + 12000, { answers: { seeing: "they left" } }),
    msg("hearing/line", T + 13000, { line: "h-1" }), step(6, T + 15000, { answers: { seeing: "they left" } })]);
  assert.deepEqual(m.runs().map(r => r.steps.map(s => s.number).join()), ["#1,#2,#3", "#4,#5", "#6"]);
});

test("a step cut short is a moment too, though the bus never had it", () => {
  const m = made([step(1, T), ["j", null, T + 2000, { k: "tend", at: T + 2000, id: "e8-2", how: "cut", why: "a_line_came" }, null]]);
  assert.deepEqual(m.steps().map(s => s.result), ["nothing", "cut"]);
  assert.equal(m.open("step", "e8-2").made.ended.why, "a_line_came");
});

const LINE = [
  msg("hearing/line", T, { line: "h-9", called: { open: true, why: "name" }, start_us: us(T - 1800), words: "Hey Lamp, do you like it?" }),
  msg("call/verdict", T + 50, { line: "h-9", called: { open: true, why: "name" }, score: 0.9, waited_ms: 40 }),
  msg("mind/decision", T + 900, { id: "d-4", cause_id: "h-9", acts: [{ actor: "body", verb: "nod" }] }),
  msg("voice/line", T + 1000, { text: "I do.", by: "lamp", answers: "h-9" }),
  ...over(T + 1500, { ask: "d-4-a1", who: "body", what: "nod", outcome: "did", cause: "h-9" }),
];
test("a line someone said opens with its answer and the acts that came of it", () => {
  const o = made(LINE).open("line", "h-9");
  assert.equal(o.had.heard[0].text, "Hey Lamp, do you like it?"); assert.equal(o.had.heard[0].why, "name");
  assert.deepEqual(o.came.map(a => [a.kind, a.said.map(s => s.text).join()]), [["talk", "I do."], ["body", ""]]);
  assert.equal(o.result, "spoke");
});
test("a talk shows the words of every ask that carried them, and never an ask's id", () => {
  const talk = [step(1, T, { actions: [{ kind: "talk", what: "the plant" }] }), msg("mind/decision", T + 900, { id: "d-5", cause: "moment", cause_id: "e8-1-0", said: true, says: ["d-5-s1", "d-5-s2"] })];
  assert.deepEqual(made(talk).open("step", "e8-1").came[0].said, []);
  const o = made([...talk, msg("voice/line", T + 1000, { text: "It grew.", by: "lamp", ask: "d-5-s1" }), msg("voice/line", T + 2000, { text: "A new leaf.", by: "lamp", ask: "d-5-s2", cut: true })]).open("step", "e8-1");
  assert.deepEqual(o.came[0].said.map(s => [s.text, s.cut]), [["It grew.", false], ["A new leaf.", true]]);
});
test("the voice's own word on an answer is that answer's, not a second act", () => {
  const o = made([...LINE, ...over(T + 3000, { ask: "d-4-v", who: "voice", what: "line", outcome: "did", cause: "h-9" })]).open("line", "h-9");
  assert.deepEqual(o.came.filter(a => a.said.length).map(a => [a.kind, a.said[0].text]), [["voice", "I do."]]); assert.equal(o.came.length, 2);
});
test("an act opens the moment it came of, and a reflex opens alone", () => {
  const m = made([...LINE, step(1, T + 5000, { actions: [{ kind: "body", what: "nod" }] }), msg("act/request", T + 7000, { id: "x-3", from: "attention", action: { kind: "body", what: "turn_to_face" } })]);
  assert.deepEqual([m.open("act", "d-4-a1").id, m.open("act", "e8-1-0").id], ["h-9", "e8-1"]);
  const r = m.open("act", "x-3");
  assert.equal(r.kind, "act"); assert.equal(r.came[0].what, "turn_to_face"); assert.match(r.made.none, /attention/);
});

test("the thin rows hold what the others did on the same time line", () => {
  const rows = Object.fromEntries(made(LINE).rows(T - 1000, T + 5000).map(r => [r.name, r.marks]));
  assert.equal(rows.heard.length, 1); assert.equal(rows.calls[0].good, true); assert.equal(rows.moves[0].id, "d-4-a1"); assert.equal(rows.reflexes.length, 0);
});

test("the one list of what happened: each thing once, and each step has what it had read", () => {
  const e = (n, at, more) => Object.assign({ n, at_us: at * 1000 - LESS * 1000 }, more);
  const line = e(12, T + 100, { kind: "heard", ref: "h-9", heard: { words: "I need to focus.", faced: true, called: { open: true, why: "conversation" } } });
  const said = e(13, T + 900, { kind: "said", ref: "a31", said: { text: "Okay.", answers: "h-9", cut: false } });
  const went = e(14, T + 1200, { kind: "outcome", ref: "a32", went: { who: "body", what: "move.nod", outcome: "did", undone: [] } });
  const list = (at, ...entries) => msg("world/state", at, { happened: { entries } });
  const by = (n, at, had) => { const s = step(n, at); if (had) s[3].happened_n = had; return s; };
  const m = made([by(1, T), list(T + 110, line), list(T + 910, line, said), list(T + 1210, went), by(2, T + 9000)]);
  assert.deepEqual(m.happened.map(x => x.n), [12, 13, 14]); assert.equal(m.happened[0].at, T + 100);
  const id = m.steps()[1].id, had = m.open("step", id, []).had.happened;
  assert.deepEqual([had.exact, had.entries.map(x => x.n)], [false, [12, 13, 14]]);
  const x = made([by(1, T, 11), list(T + 110, line), list(T + 910, said), list(T + 1210, went), by(2, T + 9000, 13)]);
  const told = x.open("step", x.steps()[1].id, []).had.happened;
  assert.deepEqual([told.exact, told.entries.map(y => y.n)], [true, [12, 13]]);
  assert.deepEqual([tell(line).quote, tell(line).words, tell(line).open], ["I need to focus.", ["turned to it", "for it: conversation"], { open: "line", id: "h-9" }]);
  assert.deepEqual([tell(said).quote, tell(went).words, tell({ n: 1, kind: "sudden_sound", ref: null, loud: 3 }).words], ["Okay.", ["body: move.nod", "did"], ["sudden sound", "loud 3"]]);
  // as pai_msgs::WorldHappened writes them (contract 0.145)
  const none = { n: 1, kind: "heard", ref: "h-1", heard: { faced: false, opened: "touch", sound: { for_ms: 1240, over_room_db: 9 } } };
  assert.deepEqual([tell(none).quote, tell(none).words], [null, ["no words came: a sound of 1.2 s, 9 dB over the room", "not turned to it", "not judged yet", "opened by touch"]]);
  const care = { n: 2, kind: "said", said: { text: "", by: "lamp", own: "care", care: true } }, app = { n: 3, kind: "said", ref: "a-1", said: { text: "Tea is ready.", by: "skill", app: "kitchen_timer" } };
  assert.deepEqual([tell(care).quote, tell(care).words, tell(care).open], [null, ["words it keeps to itself", "its own care line", "care"], null]);
  assert.deepEqual(tell(app).words, ["by a skill", "for kitchen timer"]);
  assert.equal(made([step(1, T)]).open("step", made([step(1, T)]).steps()[0].id, []).had.happened, null);      // a build without it
  x.clear(); assert.equal(x.happened.length, 0);
});
test("a time on the robot's clock is told as how long ago it was", () => {
  const m = made([msg("world/state", T, { people: [], stop: { id: "s-1", at_us: us(T - 60000) }, eyes: { seen_us: us(T - 900) } })]);
  assert.deepEqual(m.facts(T).map(r => r.ages.map(a => [a.name, Math.round(a.ms)])), [[["", 60000]], [["seen", 900]]]);
});
test("the place of a face is shown, and only what a person would call a change is one", () => {
  const world = (at, x, near) => msg("world/state", at, { people: [{ track: "t7", near, face: { at: [x, 0.2] } }], happened: { n: 1, entries: [] } });
  const m = made([world(T, 0.31, false), world(T + 1000, 0.32, true)]);
  assert.deepEqual(m.facts(T + 1000, T)[0].values.map(v => [v.name, v.text, v.changed]), [["near", "yes", true], ["face at", "0.32, 0.2", false]]);
  assert.equal(m.latest("world/state", T + 1000)[1].happened, undefined);
});
test("a line is told as it is being said, once, and whole when it is over", () => {
  const so = (at, words, final) => msg("hearing/line", at, { line: "h-9", words, final, called: { open: false }, start_us: us(T - 900) });
  const all = [so(T, "What is", false), so(T + 400, "What is that", false), so(T + 900, "What is that thing?", true)];
  assert.deepEqual([2, 3].map(n => made(all.slice(0, n)).heard("h-9").text), ["What is that …", "What is that thing?"]);
  assert.equal(made(all).rows(T - 1000, T + 2000)[0].marks.length, 1);
});
test("a line opens with whom it was for and the decision on it", () => {
  const said = msg("hearing/line", T, { line: "h-9", words: "What is that?", called: { open: false }, start_us: us(T - 900) });
  const m = made([said, msg("call/verdict", T + 300, { line: "h-9", called: { open: true, why: "for_me" }, waited_ms: 300 }),
    msg("mind/decision", T + 700, { id: "d-2", cause: "line", cause_id: "h-9", said: true, acts: [] }), msg("call/verdict", T + 800, { line: "h-8" })]);
  const line = m.open("line", "h-9", []);
  assert.deepEqual([line.made.decision.id, line.made.raw.id, line.had.heard.map(x => [x.text, x.why])], ["d-2", "d-2", [["What is that?", "for_me"]]]);
  assert.deepEqual(m.rows(T - 1000, T + 3000)[1].marks.map(x => [x.id, x.good]), [["h-9", true], ["h-8", false]]);
  assert.equal(m.heard("h-8").unknown, "nobody could tell");
});
test("when pai-world alone starts again, its new count is told and nothing of the old one stays", () => {
  const list = (at, ...ns) => msg("world/state", at, { happened: { n: ns[ns.length - 1], entries: ns.map(n => ({ n, kind: "near", at_us: us(at) + n })) } });
  const m = made([list(T, 1, 2, 300), list(T + 5000, 1), list(T + 6000, 2, 3)]);
  assert.deepEqual(m.since({ at: T + 100 }, { at: T + 7000 }).entries.map(e => [e.n, e.came]), [[1, T + 5000], [2, T + 6000], [3, T + 6000]]);
  assert.deepEqual(made([list(T, 1), list(T + 5000, 1)]).happened.map(e => e.came), [T + 5000]);                // it had come no further
  assert.equal(made([list(T, 1, 2), list(T, 1, 2), list(T + 9, 3)]).happened.length, 3);                         // the same list again is no new count
});
test("ten minutes are kept, and a forget takes everything but the clocks", () => {
  const m = made([...LINE, step(1, T)]);
  m.add(step(2, T + 700000)); m.trim();
  assert.deepEqual([m.steps().map(s => s.number), m.lines.size, m.outcomes.size], [["#2"], 0, 0]);
  for (const topic of ["memory/forgot", "memory/forgot_one"]) {
    const f = made([...LINE, step(1, T), msg(topic, T + 2000, {})]);
    assert.deepEqual([f.steps().length, f.lines.size, f.outcomes.size, f.open("line", "h-9"), f.offset], [0, 0, 0, null, LESS]);
  }
});
test("when the robot can't be heard, all it said goes, as on a forget", () => {
  const m = made([...LINE, step(1, T), ["x", null, T + 2000, {}, null]]);
  assert.deepEqual([m.steps().length, m.lines.size, m.topics.size, m.newest, m.offset], [0, 0, 0, 0, LESS]);
});
test("no word from before a forget comes back with a late answer", () => {
  const w = new Words(), said = (t, text) => ({ topic: "voice/heard", t: t + 5000, f: { text, request: 1 } });       // this computer is 5 s ahead
  assert.equal(w.take([said(T, "my name is Sam")], 5000, T), true); assert.equal(w.items[0].at, T);
  assert.equal(w.take([said(T, "my name is Sam")], 5000, T), false);
  w.forget(T + 4000); w.take([said(T, "my name is Sam"), said(T + 4500, "hello again")], 5000, T + 4500);
  assert.deepEqual(w.items.map(i => i.text), ["hello again"]);
});

test("a field of the world nobody told this page about still shows", () => {
  const rows = table({ state: { muted: true }, garden: { roses: 3, seen_ms_ago: 2000 }, hold: [] }, T, LESS);
  assert.deepEqual(rows, [{ name: "the room", values: [{ name: "muted", text: "yes" }], ages: [] }, { name: "garden", values: [{ name: "roses", text: "3" }], ages: [{ name: "seen", ms: 2000 }] }]);
});

test("an act's end is taken once, a started act is under way, and a skill's run and an agent's work end there too", () => {
  const act = [{ kind: "body", what: "nod" }], begun = msg("act/progress", T + 5, { id: "e8-1-0", kind: "move", status: "started", what: "nod" });
  const m = made([step(1, T, { actions: act }), msg("act/progress", T + 2, { id: "e8-1-0", kind: "move", status: "waits", what: "nod", began: false }), begun]);
  let came = m.open("step", "e8-1").came[0];
  assert.equal(came.outcome, null); assert.equal(came.started, T + 5); assert.equal(m.over.length, 0);
  for (const i of over(T + 900, { ask: "e8-1-0", who: "body", what: "nod", outcome: "cut", by: "voice" })) m.add(i);
  came = m.open("step", "e8-1").came[0];
  assert.equal(came.outcome.outcome, "cut"); assert.equal(came.outcome.by, "voice"); assert.equal(m.over.length, 1);
  for (const [went, ends] of [["did", "did"], ["failed", "failed"], ["dropped", "dropped"]]) assert.equal(made(over(T, { ask: "a", who: "light", what: "glow", outcome: went })).over[0][1].outcome, ends);
  for (const who of ["skills", "tasks"]) assert.deepEqual(made(over(T, { ask: "s", who, what: "light-out", outcome: "did" })).over.map(([, o]) => [o.who, o.outcome]), [[who, "did"]]);
  m.add(["m", "memory/forgot", T + 1000, {}, 1]);
  assert.equal(m.over.length + m.started.size, 0);
});

test("an agent's job is told from its hand-over to its end, with where its seconds went", () => {
  const of = (at, what, more) => msg("agent/step", at, Object.assign({ what, outcome: "ok", bytes_in: 0, bytes_out: 0, ms: 0, at_unix_ms: at }, more));
  const h = { engine: "hermes", agent: "a1" };
  const items = [
    of(T, "handed", { ...h, name: "spoken", outcome: "accepted", ms: 200 }),
    of(T + 100, "doing", { ...h, outcome: "thinking" }),
    of(T + 2100, "model_call", { name: "chat", ms: 2000 }),
    of(T + 2200, "doing", { ...h, name: "service_read", outcome: "started" }),
    of(T + 3000, "doing", { ...h, name: "service_read", outcome: "finished" }),
    of(T + 3100, "asked_leave", { engine: "hermes", outcome: "deny" }),
    of(T + 5200, "ended", { ...h, name: "spoken", outcome: "answered", ms: 5200 }),
    of(T + 5250, "model_call", { name: "chat", ms: 1500 }),            // said once its last byte is written, so a little after the end
    of(T + 9000, "model_call", { name: "search", ms: 300, outcome: "http_429" }),
  ];
  const { jobs, untold } = made(items).jobs(T + 9999);
  assert.equal(jobs.length, 1);
  const j = jobs[0];
  assert.deepEqual([j.engine, j.made_for, j.from, j.end, j.outcome], ["hermes", "spoken", T - 200, T + 5200, "answered"]);
  assert.deepEqual(j.did.map(d => [d.what, d.ms, d.good]),
    [["asked the model", 2000, true], ["service_read", 800, true], ["asked for leave", 0, false], ["asked the model", 1500, true]]);
  assert.deepEqual(untold.map(d => [d.what, d.good]), [["searched the web", false]]);
  // As it stood in the middle of it.
  const then = made(items).jobs(T + 2500).jobs[0];
  assert.deepEqual([then.end, then.did[1].what, then.did[1].ms], [null, "service_read", null]);
  // Two at once: whose a call of the model is isn't known, and it is said so.
  const two = made([of(T, "handed", { ...h, outcome: "accepted" }), of(T + 1, "handed", { engine: "hermes", agent: "a2", outcome: "accepted" }), of(T + 900, "model_call", { name: "chat", ms: 800 })]).jobs(T + 1000);
  assert.deepEqual([two.jobs.length, two.untold.length, two.jobs[0].did.length], [2, 1, 0]);
});

test("two jobs handed to computers at once are told apart by their tasks, and so are two of one agent", () => {
  const of = (at, what, task, more) => msg("agent/step", at, Object.assign({ what, engine: "harness", outcome: "ok", ms: 0, task, store_id: "s" }, more));
  const { jobs } = made([
    of(T, "handed", 1, { name: "new" }), of(T + 1000, "handed", 2, { name: "new" }), of(T + 2000, "handed", 3, { name: "new" }),
    of(T + 3000, "doing", 2, { agent: "c2", outcome: "started" }), of(T + 4000, "doing", 1, { agent: "c1", outcome: "started" }),
    of(T + 5000, "ended", 3, { agent: "c3", outcome: "done" }), of(T + 6000, "ended", 1, { agent: "c1", outcome: "done" }),
    of(T + 7000, "handed", 4, { agent: "c2", name: "reply" }), of(T + 8000, "ended", 4, { agent: "c2", outcome: "done" }),
  ]).jobs(T + 9000);
  assert.deepEqual(jobs.map(j => [j.task, j.id, j.from, j.end]),
    [[4, "c2", T + 7000, T + 8000], [3, "c3", T + 2000, T + 5000], [2, "c2", T + 1000, null], [1, "c1", T, T + 6000]]);
});

test("a computer's job gets its id once it runs, and a stop is not a second job", () => {
  const of = (at, what, more) => msg("agent/step", at, Object.assign({ what, engine: "harness", outcome: "ok", ms: 0 }, more));
  const { jobs } = made([
    of(T, "handed", { name: "new", ms: 3000 }), of(T + 3000, "doing", { agent: "c1", outcome: "started" }), of(T + 6000, "doing", { agent: "c1", outcome: "working" }),
    of(T + 9000, "stopped", { agent: "c1", name: "close", ms: 400 }), of(T + 9500, "ended", { agent: "c1", outcome: "stopped" }),
    of(T + 20000, "handed", { name: "new", outcome: "timeout", ms: 5000 }),
  ]).jobs(T + 30000);
  assert.deepEqual(jobs.map(j => [j.id, j.from, j.end, j.outcome, j.did.map(d => d.what)]),
    [[null, T + 15000, T + 20000, "timeout", []], ["c1", T - 3000, T + 9500, "stopped", ["stopped: close"]]]);
});

// The rows as record_loop.py gives them
const row = (id, what, at, by, facts, words, more) => Object.assign({ id, what, by, at_ms: T + at + 1, at_us: us(T + at), facts: facts || {}, words: words || {} }, more);
const heardEntry = { n: 7, kind: "heard", ref: "h-9", at_us: us(T - 900), since_us: us(T - 1900), heard: { words: "It was a long day.", called: { open: true, why: "window" } } };
const THOUGHT = {
  id: "e8-321", parts: { p7: JSON.stringify(heardEntry), p6: JSON.stringify({ n: 6, kind: "near", at_us: us(T - 9000) }) },
  prior: [row("e8-320", "facts", -5000, "stream", {}, { world: { muted: false, room: "dark", happened: { n: 6, entries: [{ part: "p6" }] } } }), row("e8-320", "answered", -3000, "stream", { ended: "whole", took_ms: 2000 }, { text: "seeing: a desk\nmood: calm\nactions: none" })],
  rows: [
    row("e8-321", "facts", 0, "stream", {}, { world: { muted: false, room: "lit", happened: { n: 7, entries: [{ part: "p6" }, { part: "p7" }] } } }),
    row("e8-321", "asked", 0, "stream", { cause: "event", cause_id: "h-9", pictures: [us(T - 600), us(T - 200)] }),
    row("e8-321", "answered", 1800, "stream", { ended: "whole", took_ms: 1800 }, { text: "seeing: a desk\n**mood:** tender\naction selection: stay close\nattending: the hand\nactions:\n- move: a thing left out\n- act: sway\n- light: dimmer {\"seconds\": 60}\n- talk: how the day was (asked)" }),
    row("e8-321-0", "turn", 1810, "act", { kind: "act", name: "sway", from: "thought", turn: "given" }), row("e8-321-0", "did", 4000, "act", { ask: "e8-321-0", who: "body", what: "sway", outcome: "did", took_ms: 2000 }),
    row("e8-321-1", "turn", 1820, "act", { kind: "call", name: "light", from: "thought", turn: "given" }), row("e8-321-1", "did", 5000, "act", { ask: "e8-321-1", who: "light", what: "light.dimmer", outcome: "cut", why: "replaced" }),
    row("e8-321-2", "turn", 1830, "act", { kind: "talk", from: "thought", turn: "given" }),
    row("d-4", "ended", 3000, "talker", { cause: "moment", cause_id: "e8-321-2", said: true }, { sent: "Come, sit down.", acts: [] }), row("d-4-s1", "said", 2900, "act", { ask: "d-4-s1", elsewhere: true }),
  ] };

test("a thought out of the day's record opens as one of the last 10 minutes does", () => {
  const m = recorded(THOUGHT), o = m.open(m.kind("e8-321"), "e8-321", []);
  assert.equal(o.kind, "step"); assert.equal(o.took, 1800); assert.equal(Math.round(o.had.seen), T - 199);      // the rows are written 1 ms after
  assert.deepEqual(o.had.cause.text, "someone spoke");
  assert.deepEqual(o.had.happened.entries.map(e => e.n), [7]);                        // the thought before had read the other
  assert.deepEqual(o.had.heard.map(x => [x.id, x.text, x.called]), [["h-9", "It was a long day.", true]]);
  assert.deepEqual(o.had.facts.filter(r => r.values.some(v => v.changed)).map(r => r.name), ["room"]);
  assert.deepEqual(o.made.answers.map(a => [a.name, a.text, a.changed]), [["seeing", "a desk", false], ["mood", "tender", true], ["selection", "stay close", true]]);
  assert.deepEqual(o.came.map(a => [a.id, a.kind, a.what, a.outcome && a.outcome.outcome]), [["e8-321-0", "act", "sway", "did"], ["e8-321-1", "light", "dimmer", "cut"], ["e8-321-2", "talk", "how the day was", null]]);
  assert.deepEqual(o.came[1].args, { seconds: 60 });
  assert.deepEqual(o.came[2].said.map(s => s.text), ["Come, sit down."]);
  assert.equal(m.open(m.kind("e8-321-1"), "e8-321-1", []).act, "e8-321-1");
  assert.equal(m.kind("e8-999"), null);
});

test("a thought keeps its own time though the robot started again since the one before it", () => {
  const start = T - 60000, now = r => Object.assign({}, r, { at_us: (r.at_ms - 1 - start) * 1000 });      // its clock began a minute ago
  const one = Object.assign({}, THOUGHT, { rows: THOUGHT.rows.map(now) }), o = recorded(one).open("step", "e8-321", []), was = recorded(THOUGHT).open("step", "e8-321", []);
  assert.ok(Math.abs(o.at - was.at) < 5, String(o.at - was.at));
  assert.deepEqual(o.made.answers, was.made.answers);
  assert.deepEqual(o.had.facts.filter(r => r.values.some(v => v.changed)).map(r => r.name), ["room"]);
});

test("a line out of the record has its words from what pai-mind was asked, and the world it was told of", () => {
  const m = recorded({ parts: {}, rows: [
    row("h-3", "verdict", 50, "act", { line: "h-3", called: { open: true, why: "name" } }),
    row("d-7", "facts", 60, "talker", { cause: "line", cause_id: "h-3" }, { world: { room: "lit" } }),
    row("d-7", "asked", 70, "talker", { cause: "line", cause_id: "h-3", round: 1 }, { messages: [{ role: "system", content: "x" }, { role: "user", content: "How are you?" }] }),
    row("d-7", "answered", 970, "talker", { cause: "line", cause_id: "h-3", round: 1, first_ms: 400, took_ms: 900 }, { text: "Fine!" }),
    row("d-7", "ended", 2000, "talker", { cause: "line", cause_id: "h-3", said: true }, { sent: "Fine!", acts: [] }), row("d-7-s1", "said", 600, "act", { ask: "d-7-s1", answers: "h-3", elsewhere: true }) ] });
  const o = m.open(m.kind("h-3"), "h-3", []);
  assert.deepEqual([o.kind, o.result, o.had.heard[0].text, o.had.facts.map(r => r.name)], ["line", "spoke", "How are you?", ["room"]]);
  assert.deepEqual([o.made.model.first_ms, o.made.model.end_ms, o.came[0].said[0].text], [400, 900, "Fine!"]);
});

test("an answer that looked something up is one moment, and told in plain words", () => {
  const { plainly } = require("./moments.js"), ask = { cause: "line", cause_id: "h-3" }, later = { cause: "moment", cause_id: "found-1", answers: "h-3" };
  const world = { world: { room: "lit" } }, q = { messages: [{ role: "user", content: "Will it rain?" }] };
  // the voice's own word on the later part may name the line too: heard once all the same
  const of = on => recorded({ parts: {}, rows: [
    row("h-3", "verdict", 50, "act", { line: "h-3", called: { open: true, why: "name" } }), row("d-7", "facts", 60, "talker", ask, world), row("d-7", "asked", 70, "talker", ask, q),
    row("d-7", "answered", 170, "talker", Object.assign({ took_ms: 100 }, ask), {}), row("d-7", "ended", 900, "talker", Object.assign({ said: true }, ask), { sent: "Let me look.", acts: [] }),
    row("d-7-s1", "said", 800, "act", { ask: "d-7-s1", answers: "h-3" }), row("found-1", "turn", 950, "act", { kind: "talk", from: "talk", cause: "found-1", turn: "given" }),
    row("d-9", "ended", 1000, "talker", Object.assign({ said: true }, later), { sent: "Yes. Take a coat.", acts: [] }), row("d-9-p2-s1", "said", 5000, "act", Object.assign({ ask: "d-9-p2-s1" }, on)),
    ...(on.answers ? [row("d-9-p2-s1", "did", 6000, "act", { ask: "d-9-p2-s1", who: "voice", what: "say", outcome: "did" })] : []) ] });
  for (const [m, ids] of [[of({}), ["h-3", "found-1"]], [of({ answers: "h-3" }), ["h-3", "found-1", "d-9-p2-s1"]]]) for (const id of ids) assert.deepEqual(plainly(m.open(m.kind(id), id, [])), [["They said", "“Will it rain?”"], ["It said", "“Let me look.” Then: “Yes. Take a coat.”"]], id);
  const lost = recorded({ parts: {}, rows: [row("h-4", "verdict", 50, "act", { line: "h-4", called: { open: true } }), row("d-8", "facts", 60, "talker", { cause: "line", cause_id: "h-4" }, world),
    row("d-8", "ended", 900, "talker", { cause: "line", cause_id: "h-4", quiet: "unsaid" }, { sent: "", acts: [] }), row("d-8-s1", "did", 700, "act", { ask: "d-8-s1", cause: "d-8", who: "voice", what: "say", outcome: "dropped", why: "user_interrupted" })] });
  assert.deepEqual(plainly(lost.open("line", "h-4", [])), [["They said", "something, and its words aren't here"], ["It", "wanted to say something and didn't: somebody spoke"]]);
});

test("the plain words claim nothing that isn't known", () => {
  const { plainly } = require("./moments.js"), line = (id, verdict, ...more) => { const m = recorded({ parts: {}, rows: [row(id, "verdict", 50, "act", Object.assign({ line: id }, verdict)), ...more] }); return plainly(m.open("line", id, [])).map(x => x.join(" ")); };
  // Somebody in need: their words and the lamp's are left out on purpose. It did answer.
  const care = { withheld: "care" }, ask = { cause: "line", cause_id: "h-1" };
  assert.deepEqual(line("h-1", { called: { open: true, why: "name" } }, row("d-1", "ended", 2000, "talker", Object.assign({ said: true }, ask), {}, care), row("d-1-s1", "said", 600, "act", { ask: "d-1-s1", answers: "h-1" })),
    ["They said something whose words are left out here on purpose", "What it said is left out here on purpose"]);
  const step = recorded({ rows: [row("e8-6", "asked", 0, "stream", { cause: "clock" }), row("e8-6", "answered", 900, "stream", { ended: "whole" }, {}, care)] });
  assert.deepEqual(plainly(step.open("step", "e8-6", [])).map(x => x.join(" ")), ["Whether it said something, and what, is left out here on purpose"]);
  // Whom it was for: only where that is settled.
  const heard = "They said something, and its words aren't here";
  assert.deepEqual(line("h-2", {}), [heard, "It did nothing, and nobody could tell whether this was said to it"]);
  assert.deepEqual(line("h-2", { called: { open: false } }), [heard, "It did nothing"]);
  assert.deepEqual(line("h-2", { called: { open: false }, settled: true }), [heard, "It did nothing, as this wasn't said to it"]);
  // As it comes in: before its answer has begun, and a line of its voice that has no text.
  const m = made([["m", "hearing/line", T, { line: "h-9", words: "How are you?", final: true }], ["m", "call/verdict", T + 300, { line: "h-9", called: { open: true } }]]), now = () => plainly(m.open("line", "h-9", [])).map(x => x.join(" "));
  assert.deepEqual(now(), ["They said “How are you?”", "It hasn't answered, as far as is known here"]);
  m.add(["m", "mind/decision", T + 900, { id: "d-9", cause: "line", cause_id: "h-9", said: true, acts: [], says: ["d-9-s1"] }]); m.add(["m", "voice/line", T + 900, { ask: "d-9-s1", answers: "h-9", text: null }]);
  assert.deepEqual(now(), ["They said “How are you?”", "It said something, and its words aren't here"]);
});

test("why nothing was done with a line: only a judged no is told as one", () => {
  const { plainly } = require("./moments.js"), end = verdicts => plainly(made([msg("hearing/line", T, { line: "h-9", words: "Hm.", called: { open: false }, start_us: us(T - 900) }), ...verdicts]).open("line", "h-9", []))[1][1];
  assert.equal(end([msg("call/verdict", T + 300, { line: "h-9", called: { open: false }, settled: true })]), "did nothing, as this wasn't said to it");
  assert.equal(end([msg("call/verdict", T + 300, { line: "h-9" })]), "did nothing, and nobody could tell whether this was said to it");
  assert.equal(end([]), "did nothing");
});

test("a line said twice is told twice", () => {
  const { plainly } = require("./moments.js"), m = made([msg("hearing/line", T, { line: "h-9", words: "Again?", start_us: us(T - 900) }), msg("mind/decision", T + 100, { id: "d-2", cause: "line", cause_id: "h-9", said: true, acts: [] }),
    ...[1, 2].map(n => msg("voice/line", T + 100 * n, { ask: "d-2-s" + n, answers: "h-9", text: "Yes." }))]);
  assert.equal(plainly(m.open("line", "h-9", []))[1][1], "“Yes.” Then: “Yes.”");
});

test("a thought that was cut or kept out of the record says so, and nothing is made up for it", () => {
  const cut = recorded({ rows: [row("e8-5", "asked", 0, "stream", { cause: "clock" }), row("e8-5", "answered", 900, "stream", { ended: "asleep", took_ms: 900 }, { text: null })] }).open("step", "e8-5", []);
  assert.deepEqual([cut.result, cut.made.ended.how, cut.came], ["cut", "asleep", []]);
  const care = recorded({ rows: [row("e8-6", "asked", 0, "stream", { cause: "clock" }), row("e8-6", "answered", 900, "stream", { ended: "whole" }, {}, { withheld: "care" })] }).open("step", "e8-6", []);
  assert.deepEqual([care.made.withheld, care.made.answers], ["care", []]);
});

test("an answer is read under pai-thought's own labels", () => {
  const src = require("node:path").join(__dirname, "..", "os/crates/thought/src/record.rs"), fs = require("node:fs");
  if (!fs.existsSync(src)) return;
  const labels = /fn answer<'a>[^]*?\n}/.exec(fs.readFileSync(src, "utf8"))[0].match(/"[^"]+"/g).map(s => s.slice(1, -1));
  assert.ok(labels.length > 9);
  for (const label of labels) assert.equal(Object.values(written(label + ": so").answers)[0], "so", label);
});

require("./sent-test.js");               // the checks run this file: the other goes with it
