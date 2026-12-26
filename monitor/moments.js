// moments.js: the robot's messages, put together as moments. No page and no network: page.js draws what this makes, and
// moments-test.js runs it in node.
//
// A moment is one thing with all that belongs to it: a step of the stream (`thought/step`), an answer to a line someone
// said (`mind/decision`), a turn of the one mind (`mind/turn`, which takes the place of both), or an act no model asked for (a reflex). Each opens as the same three parts: what it had,
// what it made of it, and what came of it. They are tied by ids alone, as the day's record is (contract 0.124): an
// act's id begins with its step's or decision's, and each names what it came from.
(function (root) {
  "use strict";
  const KEEP_MS = 10 * 60 * 1000;
  // What a step led to, the first that is true (its cell's colour in the strip)
  const RESULTS = ["failed", "held", "spoke", "moved", "light", "did", "asked", "nothing"];
  // A line of a turn that says nothing of whom it was for (contract 0.155): why nobody can say
  const UNTOLD = "nobody could tell";
  const untold = (turn, line) => line.called ? null : turn.half === "talk" ? "answered with the line beside it" : turn.end === "stopped" ? "stopped before anybody could tell" : UNTOLD;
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
    if (e.judged) return { by: "judged", quote: null, open: line, words: [(e.ref || "a line") + " was " + call(e.judged)] };
    if (e.said) return { by: "said", quote: e.said.text || null, open: act, words: [e.said.text ? null : "words it keeps to itself", e.said.own ? "its own " + plain(e.said.own) + " line" : null, e.said.answers ? "answers " + e.said.answers : null, e.said.by && e.said.by !== "lamp" ? "by a " + plain(e.said.by) : null, e.said.app ? "for " + plain(e.said.app) : null, e.said.cut ? "cut short" : null, e.said.care ? "care" : null].filter(Boolean) };
    if (e.went) return { by: "did", quote: null, open: act, words: [[e.went.who, plain(e.went.what)].filter(Boolean).join(": "), plain(e.went.outcome), e.went.why ? plain(e.went.why) : null, e.went.by ? "by " + e.went.by : null,
      ...(e.went.undone || []).map(u => "not done: " + plain(u.what))].filter(Boolean) };
    const rest = Object.entries(e).filter(([k, v]) => !["n", "kind", "at_us", "since_us", "ref", "at", "came"].includes(k) && v != null);
    return { by: "room", quote: null, open: null, words: [plain(e.kind), e.ref || null, ...rest.map(([k, v]) => plain(k) + " " + (typeof v === "object" ? JSON.stringify(v) : plain(v)))].filter(Boolean) };
  }

  // An act's end, by the part that did it: from act/progress for the five sorts of act it tells, and from robot/outcome for a
  // skill's run, a work and an app's tool, which are no act there. The same end is on both for now, so each is taken from one.
  const PART = { speech: "voice", move: "body", light: "light", timer: "schedule", setting: "actions" }, NO_ACT = new Set(["skills", "tasks", "apps"]);
  function ending(topic, b) {
    if (topic === "robot/outcome") return NO_ACT.has(b.who) ? b : null;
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
      this.minds = new Map();                  // the mind's turn id -> its newest mind/turn, [at, body]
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
        else if (topic === "robot/outcome" || topic === "act/progress") {
          const end = ending(topic, body);
          if (end) { push(this.outcomes, end.ask, [at, end]); insert(this.over, [at, end]); }
          else if (body.status === "started") this.started.set(body.id, at);
        }
        else if (topic === "hearing/line") this.line(body.line).line = [at, body];
        else if (topic === "call/verdict") this.line(body.line).verdicts.push([at, body]);
        else if (topic === "mind/turn") {
          this.minds.set(body.id, [at, body]);
          for (const l of body.lines || []) {                      // said as the turn begins and as it ends: one word on the line
            const v = this.line(l.line).verdicts, i = v.findIndex(([, x]) => x.turn === body.id);
            if (i < 0) v.push([at, { line: l.line, called: l.called || null, untold: untold(body, l), waited_ms: l.took_ms, turn: body.id }]);
          }
        }
        else if (topic === "thought/listening") this.line(body.line).listening = [at, body];
      } else if (kind === "j") {
        insert(this.journal, [at, body]);
        if (body.k === "tstep" || body.k === "tend") this.ends.set(body.id, Object.assign(this.ends.get(body.id) || {}, { [body.k]: body, at }));
        else if (body.k === "cact") this.choices.set(body.id, body);
        else if (body.k === "mline") this.line(body.line).model = body;
      } else return;
      if (at > this.newest) this.newest = at;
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
      for (const [k, v] of this.minds) if (v[0] < floor) this.minds.delete(k);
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
      const said = this.all("voice/line").filter(([, b]) => asks.has(b.ask)).map(([at, b]) => ({ at, text: b.text, cut: !!b.cut }));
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
      for (const [at, b] of this.minds.values()) if (b.half || b.end === "failed") out.push(this.turn(at, b));
      out.sort((x, y) => x.at - y.at);
      for (const s of out) if (s.body) { s.same = this.same(s, before); before = s; }
      this.made = out; this.madeAt = this.version;
      return out;
    }
    // One turn of the mind (mind/turn, contract 0.155), as a step. It has no words: those are in the day's record.
    turn(at, b) {
      const began = Math.min(this.unix(b.began_us, at), at), lines = (b.lines || []).map(l => l.line);
      let acts = (b.asked || []).map(id => this.whole(id));
      if (lines.length) acts = this.answered(lines, acts, b.id);
      const early = { failed: "failed", superseded: "cut", stopped: "cut" }[b.end];
      const body = Object.assign({}, b, { cause: b.new_n == null && !lines.length ? "clock" : "change", cause_id: lines[lines.length - 1] || this.ref(b.new_n), answers: {} });
      return { kind: "step", id: b.id, number: number(b.id), at: began, end: at, took: b.end ? Math.round(at - began) : null, body, acts, lines, turn: b,
               result: early && !(early === "cut" && acts.length) ? early : this.result(acts),
               ended: early ? { how: early, why: b.why || { superseded: "a_newer_line", stopped: "a_stop" }[b.end] } : null };
    }
    ref(n) { const e = n == null ? null : this.happened.find(x => x.n === n); return e ? e.ref || null : null; }
    // What the thinking half took up, as [at, step], whichever message told it
    thoughts() { return this.steps().filter(s => s.body && !(s.lines || []).length).map(s => [s.end, Object.assign({}, s.body, { actions: s.acts })]); }

    // The same as the step before it: nothing chosen, nothing new heard, and every answer word for word
    same(s, before) {
      if (!before || s.acts.length || before.acts.length || this.between("hearing/line", before.end, s.end).length) return false;
      if (s.turn || before.turn) return !!(s.turn && before.turn) && s.turn.new_n == null && before.turn.new_n == null && !s.ended && !before.ended && !s.lines.length && !before.lines.length
        && (s.body.felt || {}).kind === (before.body.felt || {}).kind;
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
        { name: "calls", marks: this.between("mind/turn", from, to).filter(([, b]) => !b.half || !b.end).flatMap(([at, b]) => (b.lines || []).map(l => (
          { at, id: l.line, open: "line", good: !!(l.called && l.called.open), text: !l.called ? untold(b, l) : l.called.open ? "for the lamp, " + (l.called.why || "?") : "not for the lamp" }))).concat(within("call/verdict", ([at, b]) => ({ at, id: b.line, open: "line", good: !!(b.called && b.called.open), text: (b.kind || "call") + ": " + (b.called && b.called.open ? "for the lamp, " + (b.called.why || "?") : "not for the lamp") }))) },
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
               called: !!(called && called.open), why: called ? called.why || null : null,
               kind: verdict ? verdict.kind || null : null, score: verdict && verdict.score != null ? verdict.score : null, waited: verdict ? verdict.waited_ms : null,
               unknown: verdict && !verdict.called ? verdict.untold || UNTOLD : null, by: l.listening ? { step: l.listening[1].step || null, for_me: l.listening[1].for_me } : null,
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
      const base = { kind: "step", id, number: s.number, title: (s.turn ? ({ talk: "answer ", think: "thought " }[s.turn.half] || "question ") : "step ") + s.number, at: s.at, end: s.end, took: s.took, result: s.result, step: s };
      if (!b) return Object.assign(base, { had: this.had(s.at, then, null, [], words), made: { ended: s.ended, answers: [] }, came: [] });
      const lines = [...new Set(this.between("hearing/line", then, s.at).map(([, x]) => x.line).filter(Boolean))];
      for (const x of s.lines || []) if (!lines.includes(x)) lines.push(x);
      if (b.cause_id && this.lines.has(b.cause_id) && !lines.includes(b.cause_id)) lines.push(b.cause_id);
      const old = before ? before.body.answers || {} : null;
      const answers = Object.entries(b.answers || {}).filter(([, v]) => v).map(([name, text]) => ({ name, text, changed: !!old && old[name] !== text }));
      const feltOld = before && before.body.felt ? before.body.felt.kind : null, felt = b.felt ? b.felt.kind : null;
      return Object.assign(base, {
        had: this.had(s.at, then, this.cause(b.cause, b.cause_id), lines, words, b.seen_at_us ? this.unix(b.seen_at_us, s.at) : null,
                       s.turn && b.happened_n != null ? { n: b.new_n != null ? b.new_n - 1 : b.happened_n } : { n: before ? before.body.happened_n : null, at: then }, { n: b.happened_n, at: s.at }),
        made: { answers, felt: b.felt ? { name: b.felt.kind, since: this.unix(b.felt.since_us, null), changed: felt !== feltOld } : null,
                lastSaw: b.last_saw ? { at: this.unix(b.last_saw.at_us, null), text: b.last_saw.what } : null, withheld: b.withheld || null,
                ended: s.ended || (this.ends.get(id) || {}).tend || null, raw: s.turn || b, turn: s.turn || null },
        came: s.acts });
    }
    cause(cause, id) {
      if (!id) return { text: cause === "clock" ? "the clock: nothing new" : "something changed", id: null };
      if (this.lines.has(id)) return { text: "someone spoke", id, open: "line" };
      if (this.outcomes.has(id)) { const o = this.outcomes.get(id).slice(-1)[0][1]; return { text: "its own " + (o.what || "act") + " ended: " + o.outcome, id, open: "act" }; }
      const ev = this.all("world/events").filter(([, b]) => b.ref === id || b.id === id).slice(-1)[0];
      return { text: ev ? "in the room: " + ev[1].kind : "something changed", id };
    }
    // The words said in answer to these lines, on the voice's own act among `came`, or as one more
    answered(lines, came, id) {
      const said = this.all("voice/line").filter(([, b]) => lines.includes(b.answers)).map(([t, b]) => ({ at: t, text: b.text, cut: !!b.cut }));
      const voiced = came.find(a => a.kind === "voice" && !a.said.length);          // the voice's own word on that answer
      if (said.length && voiced) voiced.said = said;
      else if (said.length && !came.some(a => a.said.length)) return [{ id, kind: "talk", what: "the answer", answers: lines[0], args: {}, turns: [], outcome: null, choice: null, said }, ...came];
      return came;
    }
    openLine(id, words) {
      const l = this.lines.get(id);
      if (!l) return null;
      const h = this.heard(id, words), decisions = this.all("mind/decision").filter(([, b]) => b.cause_id === id || (b.also || []).includes(id));
      const turn = this.steps().filter(s => s.lines && s.lines.includes(id)).slice(-1)[0];
      const d = decisions.length ? decisions[decisions.length - 1] : null, m = l.model;
      const ids = new Set();
      if (d) for (const map of [this.requests, this.turns, this.outcomes]) for (const k of map.keys()) if (parent(k) === d[1].id) ids.add(k);
      for (const map of [this.requests, this.outcomes]) for (const [k, v] of map) if (v.some(([, b]) => b.cause === id)) ids.add(k);
      for (const k of turn && turn.turn.asked || []) ids.add(k);
      const came = this.answered([id], [...ids].sort().map(k => this.whole(k)), d ? d[1].id : id), at = d ? decisions.find(([, b]) => b.id === d[1].id)[0] : turn ? turn.end : h.at;
      return { kind: "line", id, number: number(id), title: "line " + number(id), at: h.start, end: Math.max(at, ...came.map(a => a.outcome ? a.outcome.at : 0)), result: turn && turn.ended && !came.length ? turn.result : this.result(came),
               took: m ? m.end_ms : turn ? turn.took : null, had: this.had(h.at, h.start - 5000, null, [id], words, null, null, { n: d ? d[1].happened_n : turn ? turn.body.happened_n : null, at }),
               made: { answers: [], decision: d ? d[1] : null, model: m || null, raw: d ? d[1] : turn ? turn.turn : null, turn: turn ? turn.turn : null, ended: turn ? turn.ended : null }, came };
    }
    openAct(id) {
      const a = this.whole(id), up = parent(id);
      const of = this.steps().find(s => s.turn && s.acts.some(x => x.id === id));
      if (of) return Object.assign(this.openStep(of.id), { act: id });
      if (this.steps().some(s => s.id === up)) return Object.assign(this.openStep(up), { act: id });
      const d = this.all("mind/decision").filter(([, b]) => b.id === up).slice(-1)[0];
      if (d && this.lines.has(d[1].cause_id)) return Object.assign(this.openLine(d[1].cause_id), { act: id });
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
      if (/(^|_)since_us$/.test(k)) return ["since", offset == null ? null : Math.max(0, at - (v / 1000 + offset))];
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
      if (v == null) continue;
      if (k === "people" && Array.isArray(v)) for (const p of v) { const { track, id, ...rest } = p; row("person " + (track || id || "?"), rest); }
      else if (k === "watching_s") rows.push({ name: "watching", values: [], ages: [{ name: "for", ms: v * 1000 }] });
      else if (Array.isArray(v)) { if (v.length) row(label(k), { [k]: v }); }
      else row(k === "state" ? "the room" : label(k), v);
    }
    return rows;
  }

  const api = { Moments, Words, tell, table, number, parent, insert, lastBefore, KEEP_MS, RESULTS };
  if (typeof module !== "undefined" && module.exports) module.exports = api; else root.MomentsLib = api;
})(typeof self !== "undefined" ? self : this);
