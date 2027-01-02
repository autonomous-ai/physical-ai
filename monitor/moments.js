// moments.js: the robot's messages, put together as moments. No page and no network: page.js draws what this makes, and
// moments-test.js runs it in node.
//
// A moment is one thing with all that belongs to it: a step of the stream (`thought/step`), an answer to a line someone
// said (`mind/decision`), or an act no model asked for (a reflex). Each opens as the same three parts: what it had,
// what it made of it, and what came of it. They are tied by ids alone, as the day's record is (contract 0.124): an
// act's id begins with its step's or decision's, and each names what it came from.
(function (root) {
  "use strict";
  const KEEP_MS = 10 * 60 * 1000;
  // What a step led to, the first that is true (its cell's colour in the strip)
  const RESULTS = ["failed", "held", "spoke", "moved", "light", "did", "asked", "nothing"];
  // A verdict that says nothing of whom a line was for
  const UNTOLD = "nobody could tell";
  const REFLEX = new Set(["attention", "expression"]);
  const HELD = new Set(["passed", "refused", "dropped"]);

  function insert(arr, item) {                 // keeps [at, ...] in time order; messages come nearly so
    let i = arr.length;
    while (i > 0 && arr[i - 1][0] > item[0]) i--;
    arr.splice(i, 0, item);
  }
  function lastBefore(arr, t) {                // the place of the newest item at or before t, or -1
    let lo = 0, hi = arr.length - 1, at = -1;
    while (lo <= hi) { const m = (lo + hi) >> 1; if (arr[m][0] <= t) { at = m; lo = m + 1; } else hi = m - 1; }
    return at;
  }
  function push(map, key, value) {
    if (key == null) return;
    const list = map.get(key);
    if (list) list.push(value); else map.set(key, [value]);
  }
  const number = id => { const m = /(\d+)$/.exec(id || ""); return m ? "#" + m[1] : id || "?"; };
  // "e8-321-0" belongs to "e8-321": its place in the step is the last part (a talker's act is "d-…-a1")
  const parent = id => typeof id === "string" ? id.replace(/-a?\d+$/, "") : null;

  const plain = s => String(s == null ? "" : s).replace(/_/g, " ");
  const insertBy = (arr, x, key) => {          // by its number, and never twice
    let i = arr.length;
    while (i && key(arr[i - 1]) > key(x)) i--;
    if (!i || key(arr[i - 1]) !== key(x)) arr.splice(i, 0, x);
  };
  // One entry of what happened (`happened` in world/state) in words: {quote, by, words: [...], open}. What it doesn't know it still tells, by its names.
  function tell(e) {
    const line = e.ref ? { open: "line", id: e.ref } : null, act = e.ref ? { open: "act", id: e.ref } : null;
    const call = c => c ? (c.open ? "for it" + (c.why ? ": " + plain(c.why) : "") : "not for it" + (c.why ? ": " + plain(c.why) : "")) : "not judged yet";
    if (e.heard) {
      const x = e.heard, whose = x.who || (x.face ? "face " + x.face : null);
      return { by: "heard", quote: x.words || null, open: line, words: [x.words ? null : "no words came" + (x.sound ? ": a sound of " + (x.sound.for_ms / 1000).toFixed(1) + " s" + (x.sound.over_room_db != null ? ", " + x.sound.over_room_db + " dB over the room" : "") : ""), whose, x.faced ? "turned to it" : "not turned to it", call(x.called), x.opened ? "opened by " + plain(x.opened) : null, x.care ? "care" : null].filter(Boolean) };
    }
    if (e.judged) return { by: "judged", quote: null, open: line, words: [(e.ref ? "line " + number(e.ref) : "a line") + " was " + call(e.judged)] };
    if (e.said) return { by: "said", quote: e.said.text || null, open: act, words: [e.said.text ? null : "words it keeps to itself", e.said.own ? "its own " + plain(e.said.own) + " line" : null, e.said.answers ? "answers line " + number(e.said.answers) : null, e.said.by && e.said.by !== "lamp" ? "by a " + plain(e.said.by) : null, e.said.app ? "for " + plain(e.said.app) : null, e.said.cut ? "cut short" : null, e.said.care ? "care" : null].filter(Boolean) };
    if (e.went) return { by: "did", quote: null, open: act, words: [[e.went.who, plain(e.went.what)].filter(Boolean).join(": "), plain(e.went.outcome), e.went.why ? plain(e.went.why) : null, e.went.by ? "by " + e.went.by : null,
      ...(e.went.undone || []).map(u => "not done: " + plain(u.what))].filter(Boolean) };
    const rest = Object.entries(e).filter(([k, v]) => !["n", "kind", "at_us", "since_us", "ref", "at", "came"].includes(k) && v != null);
    return { by: "room", quote: null, open: null, words: [plain(e.kind), e.ref || null, ...rest.map(([k, v]) => plain(k) + " " + (typeof v === "object" ? JSON.stringify(v) : plain(v)))].filter(Boolean) };
  }

  // An act's end, by the part that did it, from act/progress, where all of them are told (`ActSort::of`). An app's tool ends by its answer.
  const PART = { speech: "voice", move: "body", light: "light", timer: "schedule", setting: "actions", skill: "skills", work: "tasks" };
  function ending(b) {
    const outcome = b.status === "done" ? "did" : b.status === "failed" ? "failed" : b.status === "stopped" ? b.began === false ? "dropped" : "cut" : null;
    if (!outcome || !PART[b.kind]) return null;
    const { id, status, kind, began, ...rest } = b;
    return Object.assign(rest, { ask: id, who: PART[kind], outcome });
  }

  class Moments {
    constructor() { this.clear(); this.offset = null; }

    // A forget: everything goes. The clocks' offset is no memory and stays.
    clear() {
      this.topics = new Map();                 // topic -> [[at, body], ...]
      this.journal = [];
      this.turns = new Map();                  // act id -> [[at, act/turns], ...]
      this.requests = new Map();               // act id -> [[at, act/request]]
      this.outcomes = new Map();               // act id -> [[at, its end], ...]
      this.over = [];                          // every act's end, [[at, end], ...]
      this.started = new Map();                // act id -> when a person could first notice it
      this.ends = new Map();                   // step id -> {tstep, tend} from the journal
      this.choices = new Map();                // act id -> pai-choice's journal line
      this.lines = new Map();                  // heard line id -> {line, verdicts, listening, model}
      this.happened = [];                      // what happened, of world/state: each entry once, in its order, with `at` and when it came
      this.newest = 0;
      this.version = (this.version || 0) + 1;
    }

    // One item from serve.py: [kind, topic, at, body, pid]
    add([kind, topic, at, body]) {
      this.version++;
      if (kind === "o") { this.offset = body.unix_less_mono_ms; return; }
      if (kind === "x") { this.clear(); return; }                // the robot can't be heard, so a forget couldn't be
      if (kind === "m") {
        if (topic === "memory/forgot" || topic === "memory/forgot_one") this.clear();
        if (topic === "world/state" && body.happened) {
          const { happened, ...now } = body;                      // the list is kept by itself, each entry once
          // pai-world started again, and its count with it: the old numbers mean nothing beside the new ones
          const held = this.happened[this.happened.length - 1], same = held && (happened.entries || []).find(e => e.n === held.n);
          if (held && (happened.n < held.n || same && same.at_us !== held.at_us)) this.happened = [];
          for (const e of happened.entries || []) insertBy(this.happened, Object.assign({}, e, { at: this.unix(e.at_us, at), came: at }), x => x.n);
          body = now;
        }
        let arr = this.topics.get(topic);
        if (!arr) this.topics.set(topic, arr = []);
        insert(arr, [at, body]);
        if (topic === "act/turns") push(this.turns, body.id, [at, body]);
        else if (topic === "act/request") push(this.requests, body.id, [at, body]);
        else if (topic === "act/progress") {
          const end = ending(body);
          if (end) this.ended(at, end);
          else if (body.status === "started") this.started.set(body.id, at);
        }
        else if (topic === "hearing/line") this.line(body.line).line = [at, body];
        else if (topic === "call/verdict") this.line(body.line).verdicts.push([at, body]);
        else if (topic === "thought/listening") this.line(body.line).listening = [at, body];
      } else if (kind === "j") {
        insert(this.journal, [at, body]);
        if (body.k === "tstep" || body.k === "tend") this.ends.set(body.id, Object.assign(this.ends.get(body.id) || {}, { [body.k]: body, at }));
        else if (body.k === "cact") this.choices.set(body.id, body);
        else if (body.k === "mline") this.line(body.line).model = body;
      } else return;
      if (at > this.newest) this.newest = at;
    }
    ended(at, end) { this.version++; push(this.outcomes, end.ask, [at, end]); insert(this.over, [at, end]); this.newest = Math.max(this.newest, at); }
    // What an id is of here: "step", "line" or "act", or null
    kind(id) {
      if (this.steps().some(s => s.id === id)) return "step";
      const l = this.lines.get(id);
      if (l && (l.line || l.verdicts.length)) return "line";
      return this.requests.has(id) || this.outcomes.has(id) ? "act" : null;
    }
    line(id) {
      if (!this.lines.has(id)) this.lines.set(id, { line: null, verdicts: [], listening: null, model: null });
      return this.lines.get(id);
    }

    trim() {
      const floor = this.newest - KEEP_MS;
      const old = list => list.length && list[list.length - 1][0] < floor;
      for (const arr of this.topics.values()) { let n = 0; while (n < arr.length - 1 && arr[n][0] < floor) n++; if (n) arr.splice(0, n); }
      while (this.journal.length && this.journal[0][0] < floor) this.journal.shift();
      while (this.over.length && this.over[0][0] < floor) this.over.shift();
      for (const [k, at] of this.started) if (at < floor) this.started.delete(k);
      while (this.happened.length && Math.max(this.happened[0].at, this.happened[0].came) < floor) this.happened.shift();
      for (const map of [this.turns, this.requests, this.outcomes]) for (const [k, v] of map) if (old(v)) map.delete(k);
      for (const [k, v] of this.ends) if (v.at < floor) { this.ends.delete(k); }
      for (const [k, v] of this.choices) if (v.at < floor) this.choices.delete(k);
      for (const [k, v] of this.lines) {
        const at = Math.max(v.line ? v.line[0] : 0, v.verdicts.length ? v.verdicts[v.verdicts.length - 1][0] : 0, v.model ? v.model.at || 0 : 0);
        if (at && at < floor) this.lines.delete(k);
      }
    }

    all(topic) { return this.topics.get(topic) || []; }
    latest(topic, t) { const a = this.all(topic), i = lastBefore(a, t); return i < 0 ? null : a[i]; }
    between(topic, a, b) { const arr = this.all(topic); return arr.slice(lastBefore(arr, a) + 1, lastBefore(arr, b) + 1); }
    unix(us, otherwise) { return us && this.offset != null ? us / 1000 + this.offset : otherwise; }

    // The agents' jobs of agent/step, the newest first: each from its hand-over to its end, with what it did in between and
    // how long each thing took. pai-cloud and pai-skills can't tell whose a model's or a skill's call is, so one of those is
    // in a job only while it is the one open; with several open it is kept beside them, in `untold`.
    jobs(t) {
      const jobs = [], untold = [], steps = [];
      for (const [at, b] of this.all("agent/step")) if (at <= t) steps.push(Object.assign({}, b, { at, from: at - (b.ms || 0) }));
      const open = (engine, at) => jobs.filter(j => j.from <= at && (j.end == null || j.end >= at) && (!engine || !j.engine || j.engine === engine));
      const job = (b, more) => { const j = Object.assign({ id: b.agent || null, task: b.task || null, engine: b.engine || null, from: b.at, end: null, outcome: null, made_for: null, did: [] }, more); jobs.push(j); return j; };
      // A computer's job has its agent's id only once it runs: until then its task's number finds it, and with none its engine
      const same = (j, b) => !j.task || !b.task || j.task === b.task;
      const given = b => jobs.find(j => !j.id && j.end == null && b.task && j.task === b.task);
      const own = b => jobs.find(j => j.id === b.agent && j.end == null && same(j, b))
        || Object.assign(given(b) || jobs.find(j => !j.id && j.engine === b.engine && j.end == null && same(j, b)) || job(b), { id: b.agent });
      for (const b of steps) {
        if (b.what === "handed") job(b, { from: b.from, made_for: b.name || null, end: ["accepted", "ok"].includes(b.outcome) ? null : b.at, outcome: ["accepted", "ok"].includes(b.outcome) ? null : b.outcome });
        else if (b.agent && b.what === "ended") {
          // Its end may come after the stop that made it: then it is that job's word, never a new job
          const j = jobs.find(x => x.id === b.agent && x.end == null && same(x, b)) || jobs.filter(x => x.id === b.agent && same(x, b)).pop() || Object.assign(given(b) || job(b, { from: b.from }), { id: b.agent });
          j.end = b.at; j.outcome = b.outcome;
        }
        else if (b.agent) {
          const j = own(b);
          if (b.what === "stopped") j.did.push({ what: "stopped: " + b.name, from: b.from, ms: b.ms, good: b.outcome === "ok" });
          else if (b.name && b.outcome === "started") j.did.push({ what: b.name, from: b.at, ms: null, good: true });
          else for (const d of j.did) if (d.ms == null) d.ms = b.at - d.from;      // it went on to something else
        }
      }
      for (const b of steps) if (!b.agent && b.what !== "handed") {
        const its = open(["other", "tasks"].includes(b.engine) ? null : b.engine, b.from);
        const what = b.what === "model_call" ? b.name === "search" ? "searched the web" : "asked the model" : b.what === "asked_leave" ? "asked for leave" : b.what === "skill_call" ? "called a skill" : b.what === "skill_start" ? "started a skill" : plain(b.what);
        const d = { what, from: b.from, ms: b.ms, good: !["deny", "refused", "failed", "timeout", "unanswered"].includes(b.outcome) && !/^http_/.test(b.outcome), outcome: b.outcome };
        if (its.length === 1) its[0].did.push(d); else untold.push(d);
      }
      for (const j of jobs) j.did.sort((a, b) => a.from - b.from);
      return { jobs: jobs.sort((a, b) => b.from - a.from), untold: untold.sort((a, b) => b.from - a.from) };
    }

    // What became of one act: each word of pai-act's, then how it ended
    act(id) {
      const turns = (this.turns.get(id) || []).map(([at, b]) => ({ at, turn: b.turn, why: b.why || null }));
      const last = (this.outcomes.get(id) || []).slice(-1)[0];
      const choice = this.choices.get(id) || null;
      // the talker words a talk of the stream's as a decision of its own, whose cause is the talk; `says` names the voice's asks
      // that carry its words, never the words
      const worded = this.all("mind/decision").filter(([, b]) => b.cause_id === id);
      const asks = new Set([id, ...worded.flatMap(([, b]) => b.says || [])]);
      const said = this.all("voice/line").filter(([, b]) => asks.has(b.ask)).map(([at, b]) => ({ at, text: b.text, cut: !!b.cut, ask: b.ask }));
      return { id, turns, started: this.started.get(id) || null, outcome: last ? Object.assign({ at: last[0] }, last[1]) : null, choice, said, by: worded.map(([, b]) => b.id) };
    }
    result(acts) {
      const one = a => {
        const o = a.outcome && a.outcome.outcome, t = a.turns.length ? a.turns[a.turns.length - 1].turn : null;
        if (o === "failed") return "failed";
        if (a.choice || (o ? HELD.has(o) : HELD.has(t))) return "held";
        const kind = a.kind || (a.outcome && a.outcome.who);
        if (!o && !a.said.length) return "asked";      // no word that it happened, and nothing heard of it
        if (kind === "talk" || kind === "voice" || a.said.length) return "spoke";
        if (kind === "body") return "moved";
        if (kind === "light") return "light";
        return "did";
      };
      const got = new Set(acts.map(one));
      return RESULTS.find(r => got.has(r)) || "nothing";
    }

    // Every step in the time order it began, those that never finished too (the journal alone tells of them)
    steps() {
      if (this.madeAt === this.version) return this.made;
      const out = [], seen = new Set();
      let before = null;
      for (const [at, b] of this.all("thought/step")) {
        seen.add(b.id);
        const j = this.ends.get(b.id) || {}, took = j.tstep && j.tstep.ms != null ? j.tstep.ms : null;
        const began = Math.min(this.unix(b.at_us, took != null ? at - took : at), at);
        const acts = (b.actions || []).map((a, n) => Object.assign(this.act(b.id + "-" + n), { kind: a.kind, what: a.what, answers: a.answers || null, args: a.args || {} }));
        out.push({ kind: "step", id: b.id, number: number(b.id), at: began, end: at, took: took != null ? took : Math.round(at - began) || null,
                   body: b, acts, result: this.result(acts) });
      }
      for (const [id, j] of this.ends) if (j.tend && !seen.has(id))
        out.push({ kind: "step", id, number: number(id), at: j.at, end: j.at, took: null, body: null, acts: [], result: j.tend.how === "failed" ? "failed" : "cut", ended: j.tend });
      out.sort((x, y) => x.at - y.at);
      for (const s of out) if (s.body) { s.same = this.same(s, before); before = s; }
      this.made = out; this.madeAt = this.version;
      return out;
    }
    // What the thinking took up, as [at, step]
    thoughts() { return this.steps().filter(s => s.body).map(s => [s.end, Object.assign({}, s.body, { actions: s.acts })]); }

    // The same as the step before it: nothing chosen, nothing new heard, and every answer word for word
    same(s, before) {
      if (!before || s.acts.length || before.acts.length || this.between("hearing/line", before.end, s.end).length) return false;
      const words = b => JSON.stringify([b.answers, b.felt && b.felt.kind]);
      return words(s.body) === words(before.body);
    }
    // Steps in a row that are the same, as one: {steps, first, last}
    runs() {
      const out = [];
      for (const s of this.steps()) {
        const run = out[out.length - 1];
        if (run && s.same && run.last.body) { run.steps.push(s); run.last = s; } else out.push({ steps: [s], first: s, last: s });
      }
      return out;
    }

    // The thin rows under the strip: what the other programs did, on the same time line
    rows(from, to) {
      const within = (topic, f) => this.between(topic, from, to).map(f).filter(Boolean);
      const lines = new Map();
      for (const [at, b] of this.between("hearing/line", from, to)) if (b.line) lines.set(b.line, { at: lines.has(b.line) ? lines.get(b.line).at : at, id: b.line, open: "line", good: this.isCalled(b.line), text: b.line });
      const span = (who, open) => this.over.filter(([at]) => at > from && at <= to).map(([at, b]) => b.who !== who ? null
        : { at: at - (b.took_ms || 0), end: at, id: b.ask, open, good: b.outcome === "did", text: b.what + ": " + b.outcome + (b.why ? ", " + b.why : "") }).filter(Boolean);
      return [
        { name: "heard", marks: [...lines.values()] },
        { name: "calls", marks: within("call/verdict", ([at, b]) => ({ at, id: b.line, open: "line", good: !!(b.called && b.called.open), text: (b.kind || "call") + ": " + (b.called && b.called.open ? "for the lamp, " + (b.called.why || "?") : "not for the lamp") })) },
        { name: "reflexes", marks: within("act/request", ([at, b]) => REFLEX.has(b.from) ? { at, id: b.id, open: "act", good: true, text: b.from + ": " + this.asked(b).what } : null) },
        { name: "moves", marks: span("body", "act") },
        { name: "its voice", marks: span("voice", "act") },
      ];
    }
    asked(b) { const a = b.action || b; return { kind: a.kind, what: a.what, args: a.args || {}, answers: a.answers || null }; }
    isCalled(line) {
      const l = this.lines.get(line), v = l && l.verdicts.length ? l.verdicts[l.verdicts.length - 1][1] : l && l.line ? l.line[1] : null;
      return !!(v && v.called && v.called.open);
    }

    // What someone said, and whether it was for the lamp: by whom that was judged, and why
    heard(id, words) {
      const l = this.line(id), at = l.line ? l.line[0] : l.verdicts.length ? l.verdicts[0][0] : 0;
      const verdict = l.verdicts.length ? l.verdicts[l.verdicts.length - 1][1] : null;
      const called = verdict ? verdict.called : l.line ? l.line[1].called : null;
      const start = l.line ? this.unix(l.line[1].start_us, l.line[0]) : at;
      // its words: on the line itself, else the words heard nearest its time (voice/heard)
      const near = (words || []).filter(w => w.kind === "heard" && Math.abs(w.at - at) < 5000).sort((a, b) => Math.abs(a.at - at) - Math.abs(b.at - at))[0];
      return { id, at, start, text: (l.line && l.line[1].words && l.line[1].words + (l.line[1].final === false ? " …" : "")) || (near && near.text) || null,   // " …": still being said (contract 0.158)
               called: !!(called && called.open), judged: !!(verdict && verdict.called && (verdict.called.open || verdict.settled === true)), why: called ? called.why || null : null,
               kind: verdict ? verdict.kind || null : null, score: verdict && verdict.score != null ? verdict.score : null, waited: verdict ? verdict.waited_ms : null,
               unknown: verdict && !verdict.called ? UNTOLD : null, not: !!(verdict && verdict.called && verdict.called.open === false && verdict.settled === true), by: l.listening ? { step: l.listening[1].step || null, for_me: l.listening[1].for_me } : null,
               who: l.line ? l.line[1].who : null, model: l.model };
    }

    // The facts from the world at a time, as short rows: each value with its age, and whether it changed since `then`
    facts(t, then) {
      const w = this.latest("world/state", t);
      if (!w) return [];
      const was = then == null ? null : this.latest("world/state", then), old = new Map();
      if (was) for (const row of table(was[1], was[0], this.offset)) for (const v of row.values) old.set(row.name + "/" + v.name, v.text);
      const rows = table(w[1], w[0], this.offset);
      for (const row of rows) for (const v of row.values) v.changed = !!was && !MEASURED.test(v.name) && old.get(row.name + "/" + v.name) !== v.text;
      return rows;
    }

    // The one list of what happened (pai-world's), from after `from` up to `to`: {entries, exact}, or null on a build without
    // it. `from` and `to` are {n, at}: the last entry that part says it had read, else what had come by that time.
    since(from, to) {
      if (!this.happened.length) return null;
      const upto = x => x.n != null ? x.n : this.happened.reduce((n, e) => e.came <= x.at ? Math.max(n, e.n) : n, -1);
      const a = upto(from), b = upto(to);
      return { entries: this.happened.filter(e => e.n > a && e.n <= b), exact: to.n != null && from.n != null };
    }

    // One moment, opened: {had, made, came}. `words`: the words heard and said that serve.py keeps.
    open(kind, id, words) {
      if (kind === "step") return this.openStep(id, words);
      if (kind === "line") return this.openLine(id, words);
      return this.openAct(id, words);
    }
    had(at, then, cause, lines, words, seen, from, to) {
      const events = new Map();
      for (const [, b] of this.between("world/events", then, at)) events.set(b.kind || "?", (events.get(b.kind || "?") || 0) + 1);
      return { at, seen: seen || at, cause, heard: lines.map(l => this.heard(l, words)), facts: this.facts(at, then),
               events: [...events].map(([kind, n]) => ({ kind, n })), happened: this.since(from || { at: then }, to || { at }) };
    }
    openStep(id, words) {
      const steps = this.steps(), i = steps.findIndex(s => s.id === id);
      if (i < 0) return null;
      const s = steps[i], b = s.body;
      let p = i - 1;
      while (p >= 0 && !steps[p].body) p--;
      const before = p >= 0 ? steps[p] : null, then = before ? before.at : s.at - 5000;
      const base = { kind: "step", id, number: s.number, title: "step " + s.number, at: s.at, end: s.end, took: s.took, result: s.result, step: s };
      if (!b) return Object.assign(base, { had: this.had(s.at, then, null, [], words), made: { ended: s.ended, answers: [] }, came: [] });
      const lines = [...new Set(this.between("hearing/line", then, s.at).map(([, x]) => x.line).filter(Boolean))];
      if (b.cause_id && this.lines.has(b.cause_id) && !lines.includes(b.cause_id)) lines.push(b.cause_id);
      const old = before ? before.body.answers || {} : null;
      const answers = Object.entries(b.answers || {}).filter(([, v]) => v).map(([name, text]) => ({ name, text, changed: !!old && old[name] !== text }));
      const feltOld = before && before.body.felt ? before.body.felt.kind : null, felt = b.felt ? b.felt.kind : null;
      return Object.assign(base, {
        had: this.had(s.at, then, this.cause(b.cause, b.cause_id), lines, words, b.seen_at_us ? this.unix(b.seen_at_us, s.at) : null,
                       { n: before ? before.body.happened_n : null, at: then }, { n: b.happened_n, at: s.at }),
        made: { answers, felt: b.felt ? { name: b.felt.kind, since: this.unix(b.felt.since_us, null), changed: felt !== feltOld } : null,
                lastSaw: b.last_saw ? { at: this.unix(b.last_saw.at_us, null), text: b.last_saw.what } : null, withheld: b.withheld || null,
                ended: s.ended || (this.ends.get(id) || {}).tend || null, raw: b },
        came: s.acts });
    }
    cause(cause, id) {
      if (!id) return { text: cause === "clock" ? "the clock" : "something changed", id: null };
      if (this.lines.has(id)) return { text: "someone spoke", id, open: "line" };
      if (this.outcomes.has(id)) { const o = this.outcomes.get(id).slice(-1)[0][1]; return { text: "its own " + (o.what || "act") + " ended: " + o.outcome, id, open: "act" }; }
      const ev = this.all("world/events").filter(([, b]) => b.ref === id || b.id === id).slice(-1)[0];
      return { text: ev ? "in the room: " + ev[1].kind : "something changed", id };
    }
    // The words said in answer to these lines, on the voice's own act among `came`, or as one more. What an act of `came` or of
    // `more` has said by itself isn't said again here
    answered(lines, came, id, more) {
      const told = new Set([...came, ...(more || [])].flatMap(a => a.said.map(s => s.ask)));
      const said = this.all("voice/line").filter(([, b]) => lines.includes(b.answers) && !(b.ask && told.has(b.ask))).map(([t, b]) => ({ at: t, text: b.text, cut: !!b.cut, ask: b.ask }));
      const voiced = came.find(a => a.kind === "voice" && !a.said.length);          // the voice's own word on that answer
      if (said.length && voiced) voiced.said = said;
      else if (said.length && !came.some(a => a.said.length)) return [{ id, kind: "talk", what: "the answer", answers: lines[0], args: {}, turns: [], outcome: null, choice: null, said }, ...came];
      return came;
    }
    openLine(id, words) {
      const l = this.lines.get(id);
      if (!l) return null;
      const h = this.heard(id, words), decisions = this.all("mind/decision").filter(([, b]) => b.cause_id === id || (b.also || []).includes(id));
      const d = decisions.length ? decisions[decisions.length - 1] : null, m = l.model;
      const later = this.all("mind/decision").filter(([, b]) => b.answers === id && !decisions.some(([, x]) => x.id === b.id));       // what it looked up, told seconds on
      const ids = new Set();
      if (d) for (const map of [this.requests, this.turns, this.outcomes]) for (const k of map.keys()) if (parent(k) === d[1].id) ids.add(k);
      for (const map of [this.requests, this.outcomes]) for (const [k, v] of map) if (v.some(([, b]) => b.cause === id)) ids.add(k);
      const more = new Set(), of = new Set(later.map(([, b]) => b.id));
      for (const [, b] of later) if (this.requests.has(b.cause_id)) more.add(b.cause_id);
      for (const map of [this.requests, this.turns, this.outcomes]) for (const k of map.keys()) if (of.has(parent(k)) && !ids.has(k)) more.add(k);
      const then = [...more].sort().map(k => this.whole(k)), heard = new Set();
      const came = [...this.answered([id], [...ids].sort().map(k => this.whole(k)), d ? d[1].id : id, then), ...then];
      for (const a of came) a.said = a.said.filter(s => !s.ask || !heard.has(s.ask) && heard.add(s.ask));       // a talk and the voice's own act on it: heard once
      if (d && !came.some(a => a.said.length)) for (const [k, v] of this.outcomes) if (!ids.has(k) && !more.has(k) && v.some(([, b]) => b.cause === d[1].id)) came.push(this.whole(k));       // why its words weren't heard
      const at = d ? decisions.find(([, b]) => b.id === d[1].id)[0] : h.at;
      return { kind: "line", id, number: number(id), title: "line " + number(id), at: h.start, end: Math.max(at, ...came.map(a => a.outcome ? a.outcome.at : 0)), result: this.result(came),
               took: m ? m.end_ms : null, had: this.had(h.at, h.start - 5000, null, [id], words, null, null, { n: d ? d[1].happened_n : null, at }),
               made: { answers: [], decision: d ? d[1] : null, model: m || null, raw: d ? d[1] : null }, came };
    }
    openAct(id) {
      const a = this.whole(id), up = parent(id);
      if (this.steps().some(s => s.id === up)) return Object.assign(this.openStep(up), { act: id });
      const its = b => b.id === up || (b.says || []).includes(id);       // a piece of what was said, by its own id
      const d = this.all("mind/decision").filter(([, b]) => its(b)).slice(-1)[0];
      if (d && this.lines.has(d[1].cause_id)) return Object.assign(this.openLine(d[1].cause_id), { act: id });
      const told = this.all("mind/decision").find(([, b]) => (b.cause_id === id || its(b)) && this.lines.has(b.answers));
      if (told) return Object.assign(this.openLine(told[1].answers), { act: id });
      const r = this.requests.get(id), at = r ? r[0][0] : a.outcome ? a.outcome.at - (a.outcome.took_ms || 0) : 0;
      if (!at) return null;
      const from = r ? r[0][1].from : a.outcome.from || null, cause = r ? r[0][1].cause : a.outcome.cause;
      return { kind: "act", id, number: number(id), title: (from || "an act") + " " + number(id), at, end: a.outcome ? a.outcome.at : at, took: null, result: this.result([a]),
               had: this.had(at, at - 5000, cause ? this.cause("change", cause) : null, [], []), made: { answers: [], none: from ? "no model: " + from : "no model, and nobody's id", raw: r ? r[0][1] : a.outcome }, came: [a] };
    }
    whole(id) {
      const a = this.act(id), r = this.requests.get(id);
      if (r) return Object.assign(a, this.asked(r[0][1]), { from: r[0][1].from });
      return Object.assign(a, { kind: a.outcome ? a.outcome.who : null, what: a.outcome ? a.outcome.what : id, args: {}, answers: null });
    }
  }

  // The words heard and said, as media.py keeps them (/media/state.json), on the robot's clock. A forget lets go of them
  // all, and none from before it comes back with a later answer: the media session lets go of its own copy only a few
  // seconds after this page hears the forget.
  class Words {
    constructor() { this.items = []; this.forgotAt = -Infinity; }       // {at, kind: "heard" | "said", text, request}
    forget(at) { this.items = []; this.forgotAt = Math.max(this.forgotAt, at); }
    // `skew`: this computer's clock less the robot's, which the events' times are on. True when anything is new.
    take(events, skew, newest) {
      let news = false;
      for (const e of events || []) {
        const kind = { "voice/heard": "heard", "voice/said": "said" }[e.topic], f = e.f;
        if (!kind || !f || !f.text) continue;
        const at = e.t - (skew || 0);
        if (at <= this.forgotAt) continue;
        const same = this.items.find(w => w.kind === kind && Math.abs(w.at - at) < 1500 && (w.request == null || w.request === f.request));
        if (same) { news = news || same.text !== f.text; same.text = f.text; same.request = f.request; } else { this.items.push({ at, kind, text: f.text, request: f.request }); news = true; }
      }
      this.items.sort((a, b) => a.at - b.at);
      while (this.items.length && this.items[0].at < newest - KEEP_MS) this.items.shift();
      return news;
    }
  }

  // Where a face or a head is: it moves a little with every look, so it is shown and never called a change.
  const MEASURED = /^(face|head) /;
  // world/state as rows: one for each part of it and one for each person, every field there, so a new one shows itself.
  // A time ("…_ms_ago", "…_s", any "…_us", which is on the robot's one clock) is an age beside the row's name, never a change.
  function table(view, at, offset) {
    const rows = [], label = k => k.replace(/_/g, " ");
    const age = (k, v) => {
      if (typeof v !== "number") return null;
      if (/_ms_ago$/.test(k) || k === "ms_ago") return [label(k.replace(/_?ms_ago$/, "")), v];
      if (/(^|_)since_us$/.test(k)) return [label(k.replace(/_us$/, "")), offset == null ? null : Math.max(0, at - (v / 1000 + offset))];
      if (/_us$/.test(k)) return [label(k.replace(/_?(at_)?us$/, "")), offset == null ? null : Math.max(0, at - (v / 1000 + offset))];
      if (/^(here|since|.*playing|watching)_s$/.test(k)) return [label(k.replace(/_s$/, "")), v * 1000];
      return null;
    };
    const short = v => typeof v === "number" ? String(Math.round(v * 100) / 100) : typeof v === "object" ? JSON.stringify(v) : String(v);
    const row = (name, part) => {
      const r = { name, values: [], ages: [] };
      const walk = (o, pre) => {
        for (const [k, v] of Object.entries(o)) {
          if (v == null || k === "seq" || k === "at_ms" || (Array.isArray(v) && !v.length)) continue;
          const a = age(k, v);
          if (a) { if (a[1] != null) r.ages.push({ name: (pre + a[0]).trim(), ms: a[1] }); continue; }
          if (/_ms$/.test(k)) { if (v) r.ages.push({ name: (pre + label(k.replace(/_ms$/, ""))).trim(), ms: v }); continue; }
          if (typeof v === "object" && !Array.isArray(v)) walk(v, pre + label(k) + " ");
          else if (Array.isArray(v)) r.values.push({ name: (pre + label(k)).trim(), text: v.map(x => x && typeof x === "object" ? Object.values(x).filter(y => y != null && typeof y !== "object" && typeof y !== "number").join(" ") : short(x)).join(", ") });
          else if (typeof v === "boolean") r.values.push({ name: (pre + label(k)).trim(), text: v ? "yes" : "no" });
          else r.values.push({ name: (pre + label(k)).trim(), text: short(v) });
        }
      };
      if (part && typeof part === "object") walk(part, ""); else r.values.push({ name: "", text: short(part) });
      if (r.values.length || r.ages.length) rows.push(r);
    };
    for (const [k, v] of Object.entries(view)) {
      if (v == null || k === "seq" || k === "at_ms") continue;
      if (k === "people" && Array.isArray(v)) for (const p of v) { const { track, id, ...rest } = p; row("person " + (track || id || "?"), rest); }
      else if (k === "watching_s") rows.push({ name: "watching", values: [], ages: [{ name: "for", ms: v * 1000 }] });
      else if (typeof v === "number" && age(k, v)) { const [name, ms] = age(k, v); if (ms != null) rows.push({ name, values: [], ages: [{ name: "", ms }] }); }
      else if (Array.isArray(v)) { if (v.length) row(label(k), { [k]: v }); }
      else if ((k === "self" || k === "signals") && typeof v === "object") {           // each holds many parts: a row for each, "self light"
        for (const [part, x] of Object.entries(v)) {
          const its = typeof x === "number" && age(part, x);
          if (its) { if (its[1] != null) rows.push({ name: k + " " + its[0], values: [], ages: [{ name: "", ms: its[1] }] }); }
          else if (x != null && !(Array.isArray(x) && !x.length)) row(k + " " + label(part), Array.isArray(x) ? { "": x } : x);
        }
      } else row(k === "state" ? "the room" : label(k), v);
    }
    return rows;
  }

  // -- a moment out of the day's record (contract 0.124) --------------------------------------------------------------
  // The labels a thought's answer is written under, as pai-thought reads them (`answer` in os/crates/thought/src/record.rs)
  const LABELS = { seeing: "seeing", listening: "listening", people: "people", "the people": "people", mood: "mood", "the mood": "mood", awareness: "awareness", thought: "thought",
    habits: "habits", "action selection": "selection", selection: "selection", learning: "learning", "my notes": "notes", notes: "notes" };
  const KINDS = { move: "act", look: "body", "web search": "search", "when they turn to me": "talk", "when they turn": "talk" };
  // A thought's whole answer as its answers and the acts it wrote: {answers, acts: [{kind, what, args}]}
  function written(text) {
    const answers = {}, acts = [];
    let inActs = false;
    const act = (label, rest) => {
      const open = rest.indexOf("{"), what = (open < 0 ? rest : rest.slice(0, open)).replace(/\s*\(asked\)\s*$/i, "").trim();
      let args = {};
      if (open >= 0) try { args = JSON.parse(rest.slice(open).replace(/\s*\(asked\)\s*$/i, "")); } catch { /* shown in the whole answer */ }
      if (what && !/^(none|nothing)\.?$/i.test(what)) acts.push({ kind: KINDS[label] || label.replace(/ /g, "_"), what, args });
    };
    const split = line => {
      const m = /^([^:]*):(.*)$/.exec(line.trim().replace(/^[-*#\d]+/, "").replace(/^[.)]+/, "").trim());
      return m && [m[1].trim().replace(/^\*+|\*+$/g, "").toLowerCase().replace(/[_-]/g, " "), m[2].trim().replace(/^\*+|\*+$/g, "").trim()];
    };
    for (const line of String(text || "").split("\n")) {
      const got = split(line);
      if (!got) continue;
      const [label, rest] = got, dash = line.trim().startsWith("-");
      if (inActs && (dash || !(LABELS[label] || label === "attending"))) { act(label, rest); continue; }
      inActs = label === "actions";
      if (inActs) { const one = split(rest); if (one) act(one[0], one[1]); }
      else if (LABELS[label]) answers[LABELS[label]] = rest;
    }
    return { answers, acts };
  }
  // The acts as they were asked: an act's place among those sent is in its id, and one that was left out has none, so
  // each that pai-act was asked for is the next written one of its name, else of its kind. Of what was asked it has the name alone.
  function placed(acts, asked) {
    const out = [], left = acts.slice(), alike = (a, b) => a === b || (/^(act|body)$/.test(a) && /^(act|body)$/.test(b));
    const last = Math.max(-1, ...asked.keys());
    for (let n = 0; n <= last || left.length; n++) {
      const got = asked.get(n), f = got && got.kind === "call" && got.name ? Object.assign({}, got, { kind: got.name }) : got;     // a light goes as a call of its name
      if (!f) { out.push(n > last ? left.shift() : left.length && ![...asked].some(([k, x]) => k > n && alike(x.kind === "call" ? x.name : x.kind, left[0].kind)) ? left.shift() : { kind: null, what: "an act the record doesn't name", args: {} }); continue; }
      const named = left.findIndex(a => alike(a.kind, f.kind) && a.what.toLowerCase().replace(/[ -]/g, "_") === f.name), at = named < 0 ? left.findIndex(a => alike(a.kind, f.kind)) : named, a = at < 0 ? null : left.splice(0, at + 1).pop();
      out.push({ kind: f.kind, what: a ? a.what : f.name || "", args: a ? a.args : {}, answers: f.answers || null });
    }
    return out;
  }
  const whole = (v, parts) => {                // each part where it stood; one that is a thing's JSON is that thing again
    if (Array.isArray(v)) return v.map(x => whole(x, parts));
    if (!v || typeof v !== "object") return v;
    const keys = Object.keys(v);
    if (keys.length === 1 && keys[0] === "part" && typeof v.part === "string") {
      const text = parts[v.part];
      if (text == null) return null;
      try { return text.startsWith("{") ? JSON.parse(text) : text; } catch { return text; }
    }
    return Object.fromEntries(keys.map(k => [k, whole(v[k], parts)]));
  };

  // Why something wasn't said or done, for whoever doesn't know the parts' codes; any other code stands as it is.
  const BECAUSE = { hand: "a hand was on it", busy: "it was still at something else", outranked: "something else went first", user_interrupted: "somebody spoke", others_are_talking: "others were talking",
    already_said: "it had said that already", no_face: "it saw no face", no_answer: "the part for it gave no answer", expired: "it would have come too late" };
  const because = code => BECAUSE[code] || plain(code);
  // An open moment in a few plain sentences, for whoever has never seen this page: what was said to it, what it thought, what it said and did.
  // Words that are left out on purpose, of somebody in need or before a forget, are told as that: never as if nothing had been said.
  function plainly(m) {
    const d = m.made.decision, left = m.made.withheld || (d && d.withheld);
    const out = [], said = m.came.flatMap(a => a.said).filter(s => s.text), text = s => "“" + s.text.trim() + "”" + (s.cut ? " (cut short)" : "");
    const did = m.came.filter(a => !a.said.length && a.outcome && ["did", "cut"].includes(a.outcome.outcome) && ["body", "light"].includes(a.outcome.who) && a.what);
    if (m.kind === "line") { const l = m.had.heard[0]; out.push(["They said", l && l.text ? "“" + l.text.trim() + "”" : left ? "something whose words are left out here on purpose" : "something, and its words aren't here"]); }
    const thought = m.kind === "step" && m.made.answers.find(a => a.name === "thought");
    if (thought) out.push(["It thought", thought.text]);
    if (said.length) out.push(["It said", said.map(text).join(" Then: ")]);
    if (did.length) out.push([did.every(a => a.outcome.who === "light") ? "Its light" : "It did", [...new Set(did.map(a => plain(a.what.replace(/^(act|move|light)\./, "")) + (a.outcome.outcome === "cut" ? " (cut short)" : "")))].join(", ")]);
    if (!said.length && left) out.push([d && d.said ? "What it said" : "Whether it said something, and what,", "is left out here on purpose"]);
    else if (!said.length && d && d.said) out.push(["It said", "something, and its words aren't here"]);
    else if (!said.length && !did.length) {
      const lost = m.came.filter(a => a.outcome && a.outcome.outcome === "dropped" && a.outcome.why).pop(), talk = lost && ["talk", "voice"].includes(lost.kind);
      const why = d && d.quiet, l = m.kind === "line" && m.had.heard[0] || {};
      out.push(["It", m.result === "nothing" ? (l.judged && l.called && !d ? "hasn't answered, as far as is known here" : "did nothing") + (l.not ? ", as this wasn't said to it" : l.unknown ? ", and nobody could tell whether this was said to it" : why ? ": " + because(why) : "") : { held: "wanted to " + (talk ? "say" : "do") + " something and didn't" + (lost ? ": " + because(lost.outcome.why) : ""), failed: "tried, and it failed", cut: "was cut short", asked: "asked for something, and nothing says how it went" }[m.result] || "did something else"]);
    }
    return out;
  }

  // What serve.py read of the day's record, as Moments: the rows become the messages they were written from, so an older
  // moment opens as one of the last 10 minutes does. What a row doesn't hold (the picture, the feeling) is not made up.
  function recorded(got) {
    const m = new Moments(), parts = got.parts || {}, asks = new Map(), rows = [...(got.prior || []), ...got.rows].sort((a, b) => a.at_ms - b.at_ms);
    // The robot's own clock begins anew when it starts, so the thought before goes by the time its rows were written
    const less = got.rows.filter(r => r.at_us).map(r => r.at_ms - r.at_us / 1000);
    if (less.length) m.offset = Math.min(...less);
    const add = (topic, at, body) => m.add(["m", topic, at, body]), before = new Set(got.prior || []), at = r => before.has(r) ? r.at_ms : m.unix(r.at_us, r.at_ms);
    const thought = r => r.by === "stream" && /\d$/.test(r.id), known = new Set();
    for (const r of rows) if (r.what === "turn" && parent(r.id) !== r.id) {
      const n = /-(\d+)$/.exec(r.id), up = parent(r.id);
      if (n) { if (!asks.has(up)) asks.set(up, new Map()); if (!asks.get(up).has(+n[1])) asks.get(up).set(+n[1], r.facts); }
    }
    const of = (id, what) => rows.filter(r => r.id === id && r.what === what);
    for (const r of rows) {
      const f = r.facts || {}, w = r.words || {}, t = at(r);
      if (r.what === "facts") {
        const world = whole(w.world, parts);
        if (!world || typeof world !== "object") continue;
        if (world.happened) world.happened.entries = (world.happened.entries || []).filter(e => e && typeof e === "object");
        for (const e of (world.happened || {}).entries || []) if (e.heard && e.ref && !known.has(e.ref)) {      // the lines it knew of
          known.add(e.ref);
          add("hearing/line", m.unix(e.at_us, t), { line: e.ref, start_us: e.since_us || e.at_us, words: e.heard.words, who: e.heard.who, called: e.heard.called });
        }
        // An answer is told its line apart from the world, which is read only then: both stand at the line's own time
        const line = f.cause === "line" && f.cause_id, judged = line && of(line, "verdict")[0], asked = line && ((of(r.id, "asked")[0] || {}).words || {}).messages || [];
        if (line && !known.has(line)) {
          const its = asked.filter(x => x.role === "user").pop();
          known.add(line);
          add("hearing/line", judged ? at(judged) : t, { line, words: its && typeof its.content === "string" ? its.content : null });
        }
        const first = !m.happened.length;
        add("world/state", line ? Math.min(t, m.lines.get(line).line[0]) : t, world);
        if (first) for (const e of m.happened) e.came = Math.min(e.came, e.at);       // no telling when each was first told: by when it was
      } else if (r.what === "answered" && thought(r)) {
        const asked = of(r.id, "asked")[0], g = (asked || {}).facts || {}, all = of(r.id, "answered");
        if (r !== all[all.length - 1]) continue;
        const said = written(w.text);
        if (f.ended === "whole" || r.withheld || Object.keys(said.answers).length)
          add("thought/step", t, { id: r.id, at_us: asked ? asked.at_us : r.at_us, seen_at_us: Math.max(0, ...(g.pictures || [])) || null, cause: g.cause, cause_id: g.cause_id,
            answers: said.answers, actions: placed(said.acts, asks.get(r.id) || new Map()), withheld: r.withheld, text: w.text });
        if (f.ended !== "whole") m.add(["j", null, t, { k: "tend", at: t, id: r.id, how: f.ended === "failed" ? "failed" : plain(f.ended), why: w.why }]);
        if (f.took_ms != null) m.add(["j", null, t, { k: "tstep", at: t, id: r.id, ms: f.took_ms }]);
      } else if (r.what === "turn") {
        if (!m.requests.has(r.id)) add("act/request", t, { id: r.id, from: f.from, cause: f.cause, asked_by: f.asked_by, action: { kind: f.kind, what: f.name || "", args: {}, answers: f.answers } });
        add("act/turns", t, { id: r.id, turn: f.turn, why: f.why });
      } else if (r.what === "did") m.ended(t, Object.assign({}, f, { ask: f.ask || r.id }));
      else if (r.what === "verdict") add("call/verdict", t, f);
      else if (r.what === "said") {
        const by = /^(d-.*?)(?:-p\d+)?-s\d+$/.exec(r.id), sent = by && of(by[1], "ended")[0], first = by && rows.find(x => x.what === "said" && x.id.startsWith(by[1] + "-"));      // "-p3-s1": its third piece
        const text = w.text || (sent && first === r ? (sent.words || {}).sent : null);
        if (text) add("voice/line", t, Object.assign({}, f, { ask: f.ask || r.id, text }));
      } else if (r.what === "ended") {
        add("mind/decision", t, { id: r.id, cause: f.cause, cause_id: f.cause_id, answers: f.answers, also: f.also, said: f.said, quiet: f.quiet, withheld: r.withheld, acts: w.acts || [],
          says: rows.filter(x => x.what === "said" && x.id.startsWith(r.id + "-")).map(x => x.id) });
        const asked = of(r.id, "asked"), rounds = of(r.id, "answered");
        if (f.cause === "line" && asked.length && rounds.length) m.line(f.cause_id).model = { at: t, ended: f.ended, rounds: rounds.map(() => []),
          first_ms: rounds[0].facts.first_ms, end_ms: Math.max(Math.round(at(rounds[rounds.length - 1]) - at(asked[0])), rounds[0].facts.took_ms || 0) };
      }
    }
    return m;
  }

  const api = { Moments, Words, recorded, written, tell, plainly, table, number, parent, insert, lastBefore, KEEP_MS, RESULTS };
  if (typeof module !== "undefined" && module.exports) module.exports = api; else root.MomentsLib = api;
})(typeof self !== "undefined" ? self : this);
