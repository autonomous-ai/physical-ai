// sent.js: one question to the model, as it was sent, taken apart for reading: its parts in their order, the moment's lines, where each
// comes from (sources.js), and what is new in it beside the last question of the same kind. No page and no network: input.js
// draws it, sent-test.js runs it in node. Nothing here changes a word: the pieces, put together again, are the text as it was sent.
(function (root) {
  "use strict";
  const node = typeof module !== "undefined" && module.exports;
  const { PAGES, PAGES_OF, NOW, LISTS, HAPPENED, FIELDS, GROUPS, KINDS, FIRST, NEW, NEW_LOOK } = node ? require("./sources.js") : root.Sources;
  const { table } = node ? require("./moments.js") : root.MomentsLib;

  const letters = text => /[\ud800-\udbff]/.test(text) ? [...text].length : text.length;
  const linesOf = text => text.match(/[^\n]*\n|[^\n]+$/g) || [];          // each with its line end
  const bare = line => line.replace(/\n$/, "");
  // A thought's id ends in its number. A small question's ends in its name, behind a number that is its own count and no thought's
  const kindOf = id => /\d$/.test(id || "") ? "thought" : /([a-z]+)$/.exec(id || "") ? /([a-z]+)$/.exec(id)[1] : "?";

  // -- where it comes from ------------------------------------------------------------------------------------------------
  // "state.here + ~act/progress" as tags: {is: "world" | "not" | "ours" | "unknown", text, also: world/state has it too}
  function tags(from) {
    if (!from) return [{ is: "unknown", text: "source not known" }];
    return from.split(" + ").map(one => {
      const also = one[0] === "~", name = also ? one.slice(1) : one;
      if (/^(ours|our (own )?(words|pages?)|pages?(\/.*)?|.*\.md|pai-\w+, its page|the (lamp's )?clock)$/.test(name)) return { is: "ours", text: name === "ours" ? "our own words" : name };
      if (name === "ours, or a page not found in it") return { is: "unknown", text: name };
      if (/^(world\/)?state(\.|$)/.test(name)) return { is: "world", text: name.replace(/^(world\/)?state/, "world/state") };
      return { is: "not", text: name, also };
    });
  }
  // The sum its letters go to: what is made of both isn't from world/state alone
  const sumOf = from => { const all = tags(from).map(t => t.is); return ["unknown", "not", "world", "ours"].find(is => all.includes(is)); };
  // The record's own word on it (`facts.from`, a list of {from, letters} in the order of the text) goes before the table. It is of
  // all the messages, or of the newest alone where it has no more letters than that: then the table tells of those before it.
  function told(from, messages) {
    if (!Array.isArray(from) || !from.length) return null;
    if (from.some(one => one.from === "not said")) return null;     // a question that isn't put together piece by piece yet (0.603): the table tells
    const all = messages.reduce((n, m) => n + m.letters, 0), newest = messages.length ? messages[messages.length - 1].letters : 0;
    const sum = from.reduce((n, one) => n + (one.letters || 0), 0), start = sum > newest + messages.length ? 0 : all - newest, spans = [];
    let at = start;
    for (const one of from) { spans.push([at, at + (one.letters || 0), String(one.from || "")]); at += one.letters || 0; }
    return {
      start, spans,
      // the sources of the letters from `a` up to `b`; "" where it says nothing of them
      of: (a, b) => [...new Set(spans.filter(([x, y]) => x < b && y > a).map(s => s[2]))].join(" + "),
    };
  }

  // -- how old, and what is new --------------------------------------------------------------------------------------------
  const UNIT = { ms: 1, s: 1000, min: 60000, h: 3600000, day: 86400000, days: 86400000 };
  const AGE = /\b(\d+) (ms|s|min|h|days?)\b(?: (\d+) (min|h)\b)?/g;
  // The spans of time in a text, each as [ms, how exactly it is told]
  const ages = text => [...text.matchAll(AGE)].map(m => [m[1] * UNIT[m[2]] + (m[3] ? m[3] * UNIT[m[4]] : 0), m[3] ? UNIT[m[4]] : UNIT[m[2]]]);
  // A text without what passes by itself: how long, how long ago, and the time of day
  const still = (text, measured) => { const t = text.replace(AGE, "#").replace(/\b\d\d:\d\d\b/g, "#:#").trim(); return measured ? t.replace(/\d+([.,]\d+)?/g, "#") : t; };
  // Whether a span is another one than before: neither as long as it was, nor longer by the time that has passed
  const begunAnew = (now, was, passed) => { const far = 2 * Math.max(now[1], was[1]) + 1000; return Math.abs(now[0] - was[0]) > far && Math.abs(now[0] - was[0] - passed) > far; };
  // What a text is beside the last one: {same}, or {fresh: letters in lines that weren't there, end: whether all of it stands at the end, lines: which}
  function beside(text, was) {
    if (was == null) return null;
    if (text === was) return { same: true, fresh: 0, lines: new Set() };
    const had = new Map(), all = linesOf(text), lines = new Set();
    for (const l of linesOf(was)) had.set(bare(l), (had.get(bare(l)) || 0) + 1);
    let fresh = 0, first = -1;
    all.forEach((l, n) => { const k = bare(l), left = had.get(k) || 0; if (left) had.set(k, left - 1); else if (k.trim()) { fresh += letters(l); lines.add(n); if (first < 0) first = n; } });
    const behind = first < 0 ? 0 : all.slice(first).reduce((n, l) => n + letters(l), 0);
    return { same: false, fresh, end: first >= 0 && behind - fresh <= Math.max(40, behind / 10), whole: fresh >= letters(text) * .9, lines };
  }

  // -- the long texts -----------------------------------------------------------------------------------------------------
  // The messages as pieces: {message, at, part, name, from, text}. Where a piece begins is PAGES' to say
  function piecesOf(messages, kind) {
    const rows = [...(PAGES_OF[kind] || []), ...PAGES], out = [];
    let at = 0;
    messages.forEach((m, n) => {
      let now = null, back = null;
      const begin = (part, name, from) => { if (!now || now.part !== part || now.name !== name || now.from !== from) out.push(now = { message: n, at, part, name, from, text: "" }); };
      linesOf(m.text || "").forEach((line, i) => {
        const row = now && now.part === "moment" ? null : rows.find(([re, part, , , how]) => re.test(bare(line)) && (m.role !== "system" || part === "pages" || part === "earlier") && (how !== "first" || i === 0));
        const on = back;
        back = null;
        if (row) {
          if (row[4] === "line") back = on || now;
          begin(row[1], row[2] || null, row[3] || null);
        } else if (on) begin(on.part, on.name, on.from);
        else if (!now) begin("unknown", null, null);
        now.text += line; at += letters(line);
      });
    });
    return out;
  }
  const same = (a, b) => a.part === b.part;
  function partsOf(pieces) {
    const out = [];
    for (const p of pieces) { const last = out[out.length - 1]; if (last && same(last, p)) last.pieces.push(p); else out.push({ part: p.part, pieces: [p] }); }
    for (const p of out) {
      p.letters = p.pieces.reduce((n, x) => n + letters(x.text), 0);
      // for reading: a message ends its line, though the text as sent has no line end there
      p.text = p.pieces.map((x, n) => x.text + (p.pieces[n + 1] && p.pieces[n + 1].message !== x.message && !x.text.endsWith("\n") ? "\n" : "")).join("");
      p.messages = [...new Set(p.pieces.map(x => x.message + 1))];
    }
    return out;
  }
  // From when to when a long text is, as it says itself: "12:31 to 14:00", with the day where there are two
  function span(part) {
    const day = d => d.slice(0, 3), both = (a, b) => !a ? "" : !b ? a[0] : a[1] === b[1] ? (a[0] === b[0] ? a[0] : `${a[0]} to ${b[0]}`) : `${day(a[1])} ${a[0]} to ${day(b[1])} ${b[0]}`;
    const page = /^Your page of what was, from (\d\d:\d\d) on (\w+).*? to (\d\d:\d\d) on (\w+)/.exec(part.text);
    if (page) return both([page[1], page[2]], [page[3], page[4]]);
    const at = [...part.text.matchAll(/(?:^At |, until |, the last at )(\d\d:\d\d) on (\w+)/gm)].map(m => [m[1], m[2]]);
    return at.length ? both(at[0], at[at.length - 1]) : "";
  }

  // -- the moment ---------------------------------------------------------------------------------------------------------
  const WHEN = /^\s*- (?:(just now|\d+ (?:ms|s|min|h|days?)(?: \d+ (?:s|min|h))? ago|in \d+ (?:s|min|h))(?:, |: ))?(.*)$/;
  // Its lines, by what they begin with: {rows: [{group, name, text, from}], lists: [{name, title, rows: [{when, ms, text, from}]}], fields}
  function linesTold(text) {
    const out = { rows: [], lists: [], fields: null };
    let list = null, at = 0;
    for (const whole of linesOf(text)) {
      const line = bare(whole), size = letters(whole), here = { at, letters: size };
      at += size;
      if (!line.trim()) { if (list) list.letters += size; else if (out.rows.length) out.rows[out.rows.length - 1].letters += size; continue; }
      if (list && /^\s*- /.test(line) && !/^- talk: /.test(line)) {
        const [, when, what] = WHEN.exec(line), row = Object.assign(here, { when: when || null, ms: when && ages(when)[0] || null, text: what });
        const kind = list.from === null && HAPPENED.find(([re]) => re.test(what));
        row.from = list.from === null ? kind ? kind[1] : null : list.from;
        const json = /^(?:(\d+): )?(\{.*\})$/.exec(what);              // a heard line stands as its JSON, behind the number an answer names it by
        if (json) try { row.said = JSON.parse(json[2]); row.number = json[1] || null; } catch { /* it stands as it is */ }
        list.rows.push(row);
        continue;
      }
      if (list && /^ /.test(line)) { list.rows.push(Object.assign(here, { when: null, ms: null, text: line.trim(), from: list.from })); continue; }
      const heads = LISTS.find(([re]) => re.test(line));
      if (heads) { out.lists.push(list = Object.assign(here, { title: line, name: heads[1], from: heads[2], note: heads[3] === "note", rows: [] })); continue; }
      list = null;
      if (line.startsWith("The picture: {")) try { out.fields = Object.assign(here, { json: JSON.parse(line.slice(13)), from: "state" }); continue; } catch { /* told as a line no row fits */ }
      const row = NOW.find(([re]) => re.test(line));
      out.rows.push(Object.assign(here, { group: row ? row[1] : "Not known", name: row ? row[2] : "?", text: line, from: row ? row[3] : null, measured: !!row && row[4] === "measured" }));
    }
    return out;
  }
  const WAVERS = /^(face|head) |ppm|ug m3|dust mark|celsius|percent|energy|warmth/;        // a number that is never quite the same
  // Where a field stands, by its row's name in `table`: {field, group, from}
  function fieldOf(name) {
    const said = /^person /.test(name) ? "people" : name === "the room" ? "state" : name.replace(/^(self|signals) /, "$1.").replace(/ /g, "_"), field = ["", "_s", "_us", "_ms_ago"].map(end => said + end).find(f => FIELDS[f]) || said;     // `table` tells an age without its unit
    const [group, real] = FIELDS[field] || [/^(self|signals)\./.test(field) ? "Itself" : "Room"];
    return { field, group, from: "state." + (real || field) };
  }
  // The fields of "The picture: {…}", a row for each and one for each person: {group, name, plain, values: [{name, text, fresh}], ages: [{name, ms, fresh}], from}
  function fieldsOf(json, was, passed) {
    const old = new Map(), aged = new Map(), key = (r, v) => r.name + "/" + v.name;
    if (was) for (const r of table(was, 0, null)) { for (const v of r.values) old.set(key(r, v), v.text); for (const a of r.ages) aged.set(key(r, a), a.ms); }
    return table(json, 0, null).map(r => {
      const { field, group, from } = fieldOf(r.name);
      const other = v => !!was && still(old.get(key(r, v)) || "", WAVERS.test(v.name)) !== still(v.text, WAVERS.test(v.name));
      return { group, name: r.name, field, plain: r.values.length === 1 && !r.values[0].name && !r.ages.length, from,
        values: r.values.map(v => Object.assign({}, v, { fresh: other(v) })),
        ages: r.ages.map(a => Object.assign({}, a, { fresh: !!was && (!aged.has(key(r, a)) || begunAnew([a.ms, 1000], [aged.get(key(r, a)), 1000], passed)) })) };
    });
  }
  function momentOf(text, before, passed) {
    const now = linesTold(text), was = before == null ? null : linesTold(before);
    const had = was && was.rows.map(r => [still(r.text, r.measured), ages(r.text)]);
    for (const r of now.rows) {
      const like = had && had.filter(h => h[0] === still(r.text, r.measured)), mine = ages(r.text);
      r.fresh = !!had && !["Why now", "Pictures"].includes(r.group) && !(r.name === "the time") && !like.some(([, theirs]) => !mine.some((a, n) => theirs[n] && begunAnew(a, theirs[n], passed)));
    }
    const old = was && was.lists.flatMap(l => l.rows);
    for (const l of now.lists) for (const r of l.rows)
      r.fresh = !!old && !old.some(o => still(o.text) === still(r.text) && (!r.ms || !o.ms || Math.abs(r.ms[0] - o.ms[0] - passed) <= 2 * Math.max(r.ms[1], o.ms[1]) + 1000));
    now.fields = now.fields && Object.assign(now.fields, { rows: fieldsOf(now.fields.json, was && was.fields && was.fields.json, passed) });
    return now;
  }
  // What a line that was heard says, out of its JSON: {quote, about: [..]}; its id stands beside, for whoever looks for it
  function heardIn(said) {
    const { words, line, called, said_to, sound, ...rest } = said, about = [], show = v => typeof v === "object" ? JSON.stringify(v) : v === true ? "yes" : String(v).replace(/_/g, " ");
    if (words == null) about.push("no words came");
    if (said_to) about.push(String(said_to));
    if (called) about.push(called.open ? "for it" + (called.why ? ": " + show(called.why) : "") : "not called by name or touch");
    for (const [k, v] of Object.entries(rest)) if (v != null && v !== "") about.push(k.replace(/_/g, " ") + (v === true ? "" : " " + show(v)));
    if (sound) about.push("the sound: " + Object.entries(sound).map(([k, v]) => k === "for_ms" ? (v / 1000).toFixed(1) + " s" : k === "over_room_db" ? v + " dB over the room" : k.replace(/_/g, " ") + " " + show(v)).join(", "));
    return { quote: words == null ? null : String(words), about, line: line || null };
  }

  // -- the whole question -------------------------------------------------------------------------------------------------
  function messagesOf(row, parts) {
    return ((row.words || {}).messages || []).map(m => {
      const c = m.content, text = typeof c === "string" ? c : c && typeof c === "object" && typeof c.part === "string" ? (c.part in parts ? parts[c.part] : null)
        : Array.isArray(c) ? c.map(x => x && typeof x.text === "string" ? x.text : "").join("") : null;
      return { role: m.role, text, letters: letters(text || ""), missing: text == null };
    });
  }
  const PICTURES = /^(?:(\d+|Two|Three) pictures from your camera are attached: (the one of|what you saw)|Your camera's|Two pictures of the same place)/;
  // The pictures in the order they were sent, by when each was taken: [{us, ms: how long before the question, what}]
  function picturesOf(row, moment) {
    const at = (row.facts || {}).pictures || [], line = moment && moment.rows.find(r => PICTURES.test(r.text)), how = line && PICTURES.exec(line.text);
    return at.map((us, n) => ({ us, ms: row.at_us ? Math.max(0, (row.at_us - us) / 1000) : null,
      what: n === at.length - 1 ? "the newest" : how && how[2] === "the one of" && n === 0 ? "the one it last wrote down" : how && how[2] === "what you saw" ? "as it looked round" : /same place/.test(line ? line.text : "") ? "the older one" : "" }));
  }
  // `row`: an "asked" row of the day's record; `last`: the one of the same kind before it, or none
  function question(row, last, parts) {
    const kind = kindOf(row.id), facts = row.facts || {}, messages = messagesOf(row, parts), passed = last ? row.at_ms - last.at_ms : 0;
    const out = { id: row.id, kind, name: KINDS[kind] || kind, at: row.at_ms, model: facts.model || null, messages, letters: messages.reduce((n, m) => n + m.letters, 0), round: facts.round || 1,
      withheld: row.withheld || null, tooLong: !!row.too_long, missing: messages.some(m => m.missing), parts: [], sums: { world: 0, not: 0, ours: 0, unknown: 0 } };
    if (!messages.length) return out;
    const why = kind === "thought" && facts.cause ? { began: facts.cause, fresh: facts.new ? NEW[facts.new] || "new in world/state: " + facts.new : null, events: facts.events || [] }
      : ["look", "face"].includes(kind) && facts.new ? { began: facts.cause, fresh: NEW_LOOK[facts.new] || facts.new, events: facts.events || [] } : null;
    const lastMessages = last ? messagesOf(last, parts) : [], before = lastMessages.length && !lastMessages.some(m => m.missing) ? partsOf(piecesOf(lastMessages, kind)) : null;
    const given = told(facts.from, messages);
    out.parts = partsOf(piecesOf(messages, kind));
    out.parts.forEach((p, n) => {
      const old = before && before.filter(b => b.part === p.part), was = !before ? null : old.length ? old[0].text : "";
      p.number = n + 1; p.beside = beside(p.text, was); p.span = span(p);
      p.name = p.part === "pages" ? FIRST[kind] || "What it is told first" : p.part === "earlier" ? "What was earlier" : p.part === "past" ? "Its time so far" : p.part === "moment" ? "This moment" : "Not known";
      p.first = p.pieces[0].at;
      if (p.part === "moment") {
        p.moment = momentOf(p.text, was, passed);
        p.moment.why = why;
        const all = [...p.moment.rows, ...p.moment.lists.flatMap(l => l.rows), ...(p.moment.fields ? [p.moment.fields] : [])];
        if (given) for (const r of all) r.from = given.of(p.first + r.at, p.first + r.at + r.letters) || null;
        if (given && p.moment.fields && p.moment.fields.from !== "state") for (const f of p.moment.fields.rows) f.from = p.moment.fields.from;
        for (const r of all) out.sums[sumOf(r.from)] += r.letters;
        for (const l of p.moment.lists) out.sums[l.rows.length ? sumOf(l.rows[0].from) : "ours"] += l.letters;
        p.pictures = picturesOf(row, p.moment);
      } else for (const x of p.pieces) {
        if (given && x.at >= given.start) x.from = given.of(x.at, x.at + letters(x.text)) || null;
        out.sums[sumOf(x.from)] += letters(x.text);
      }
      p.froms = [...new Map((p.moment ? [...p.moment.rows, ...p.moment.lists.flatMap(l => l.rows), ...(p.moment.fields ? [p.moment.fields] : [])] : p.pieces).map(x => [x.from, x.from])).values()];
    });
    if (given) {                                  // of what it speaks of, its own count of the letters goes before any reading of the text
      out.sums = { world: 0, not: 0, ours: 0, unknown: 0 };
      for (const p of out.parts) for (const x of p.pieces) if (x.at < given.start) out.sums[sumOf(x.from)] += letters(x.text);
      for (const [a, b, from] of given.spans) out.sums[sumOf(from)] += b - a;
      out.sums.unknown += Math.max(0, out.letters - given.spans[given.spans.length - 1][1]);
    }
    out.told = !!given;
    return out;
  }
  // Every question asked beside one thought, the thought's own first, then the small ones, kind by kind and each by its time. `got`: what record_loop.py printed
  function questions(got, id) {
    const asked = r => r.what === "asked" && r.by === "stream", parts = got.parts || {};
    const own = got.rows.filter(r => asked(r) && r.id === id), small = (got.beside || []).filter(asked).sort((a, b) => a.at_ms - b.at_ms), order = Object.keys(KINDS);
    const all = [...(got.last || []).filter(asked), ...own, ...small].sort((a, b) => a.at_ms - b.at_ms);
    const place = r => { const n = order.indexOf(kindOf(r.id)); return n < 0 ? order.length : n; };
    return [...own, ...small.slice().sort((a, b) => place(a) - place(b) || a.at_ms - b.at_ms)].map(row => question(row, all.filter(r => r !== row && kindOf(r.id) === kindOf(row.id) && r.at_ms <= row.at_ms && all.indexOf(r) < all.indexOf(row)).pop() || null, parts));
  }

  const api = { questions, question, tags, sumOf, kindOf, fieldOf, heardIn, linesOf, bare, ages, still, beside, GROUPS, KINDS };
  if (node) module.exports = api; else root.SentLib = api;
})(typeof self !== "undefined" ? self : this);
