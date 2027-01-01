// input.js: the In column. For a step that is held open: exactly what the model was sent, out of the day's record (record.js reads it, sent.js
// takes it apart). While that isn't there: what the step had, as this page tells it from world/state, and one sentence that says so.
"use strict";
let sentRaw = false, sentPick = null;            // "As sent", and which question of the step is shown: its id
const sentOpen = new Set();                      // the folded parts a person opened, by kind and part

const num = n => n.toLocaleString("en-US");
const count = (n, one, more) => `${num(n)} ${n === 1 ? one : more || one + "s"}`;
const again = () => { shownKey = ""; render(); };
const newMark = () => h("span", { class: "new-mark" }, "new");
// Where something comes from: world/state and which field of it, our own words, or in red that it is NOT world/state, and what it is
function fromTags(from, page) {
  const tags = SentLib.tags(from), not = tags.filter(t => t.is === "not");
  return h("span", { class: "froms" }, tags.filter(t => t.is !== "not").map(t => h("span", { class: "tag " + t.is }, t.is === "ours" && page ? "our page" : t.text)),
    not.length ? h("span", { class: "tag not", title: not.some(t => t.also) ? "world/state has it too: this is a second way to it" : "world/state doesn't have it" }, "NOT world/state: ", not.map(t => t.text).join(", ")) : "");
}
// The sources of a whole part on one line, each kind once
function partTags(p) {
  const tags = p.froms.flatMap(f => SentLib.tags(f)), of = is => [...new Set(tags.filter(t => t.is === is).map(t => t.text))], not = of("not");
  if (p.moment) return h("span", { class: "froms" }, of("world").length ? h("span", { class: "tag world" }, "world/state") : "", not.length ? h("span", { class: "tag not" }, `and ${count(not.length, "other source")}`) : "");
  return h("span", { class: "froms" }, of("world").length ? h("span", { class: "tag world" }, "world/state") : "", of("ours").length ? h("span", { class: "tag ours" }, "our pages") : "",
    not.length ? h("span", { class: "tag not", title: not.join(", ") }, "NOT world/state: " + (not.length > 2 ? not.length + " sources" : not.join(", "))) : "", of("unknown").length ? h("span", { class: "tag unknown" }, "source not known") : "");
}

// -- the parts --------------------------------------------------------------------------------------------------------------
function whatIsNew(p) {
  const b = p.beside;
  if (p.moment) { const all = [...p.moment.rows, ...p.moment.lists.flatMap(l => l.rows)], n = all.filter(r => r.fresh).length + (p.moment.fields ? p.moment.fields.rows.filter(freshField).length : 0); return !b ? "" : h("b", {}, n ? count(n, "new thing") : p.pictures.length ? "new pictures" : "nothing new but the time"); }
  if (!b) return "no earlier one to compare";
  if (b.same) return "same as last time";
  return h("b", {}, b.whole ? "new" : b.fresh ? `${num(b.fresh)} new${b.end ? " at the end" : " in it"}` : "shorter than last time");
}
const freshField = f => f.values.some(v => v.fresh) || f.ages.some(a => a.fresh);
// The exact text, its new lines bold
function exact(text, lines, from) {
  let n = from;
  return h("pre", {}, SentLib.linesOf(text).map(l => lines && lines.has(n++) ? h("b", { class: "fresh" }, l) : l));
}
function longPart(p) {
  let line = 0;
  return p.pieces.map(x => {
    const text = exact(x.text, p.beside && p.beside.lines, line);
    line += SentLib.linesOf(x.text).length;
    return h("div", { class: "piece" }, p.pieces.length > 1 ? h("div", { class: "piece-top" }, h("b", {}, x.name || "not known"), h("span", {}, count(x.text.length, "letter")), fromTags(x.from, true)) : "", text);
  });
}
function partRow(q, p, last) {
  const key = q.kind + "/" + p.part, row = h("details", { class: "part" },
    h("summary", {}, h("span", { class: "n" }, String(p.number)), h("span", { class: "name", title: "message " + p.messages.join(" and ") + " of " + q.messages.length }, h("b", {}, p.name), p.span ? `, ${p.span}` : p.moment ? `, ${clock(q.at)}` : ""),
      h("span", { class: "size" }, count(p.letters, "letter")), h("span", { class: "news" }, whatIsNew(p)), partTags(p)));
  // The moment is open until a person folds it; all else is folded until a person opens it
  const isOpen = () => last ? !sentOpen.has("-" + key) : sentOpen.has(key);
  const fill = () => { if (row.open && row.children.length === 1) row.append(h("div", { class: "part-body" }, p.moment ? momentPart(q, p) : longPart(p))); };
  row.open = isOpen();
  fill();
  row.ontoggle = () => { if (last) sentOpen[row.open ? "delete" : "add"]("-" + key); else sentOpen[row.open ? "add" : "delete"](key); fill(); };
  return row;
}

// -- the moment -------------------------------------------------------------------------------------------------------------
const block = (title, note, ...body) => h("section", { class: "block" }, h("h4", {}, title, note ? h("span", {}, note) : ""), ...body);
function listTable(q, l) {
  const fresh = l.rows.filter(r => r.fresh).length, all = l.rows.length > 0 && fresh === l.rows.length;
  const note = count(l.rows.length, "thing") + (all ? ", all new" : fresh ? `, ${fresh} new` : l.rows.some(r => r.fresh === false) && l.rows.length ? ", told before" : "");
  return [h("div", { class: "list-top" }, h("b", {}, l.name), " ", note), h("table", { class: "rows" }, l.rows.map(r => {
    const said = r.said && SentLib.heardIn(r.said);
    return h("tr", { class: r.fresh && !all ? "fresh" : "", title: said && said.line ? "line " + said.line : null },
      h("td", { class: "when" }, r.ms ? [h("span", { class: "mono" }, clock(q.at - r.ms[0])), h("span", {}, r.when)] : ""),
      h("td", { class: "what" }, said ? [r.number ? r.number + ": " : "", said.quote ? h("b", {}, "“" + said.quote + "”") : "", said.about.map((w, n) => (n || said.quote ? ", " : "") + w)] : r.text, r.fresh && !all ? newMark() : ""),
      h("td", { class: "from" }, fromTags(r.from)));
  }))];
}
// A field's name and value in words: "window left ms", "20000" is "window left: 20 s"
const yes = text => text === "true" ? "yes" : text === "false" ? "no" : text.replace(/_/g, " ");
const told = (name, text) => / ms$/.test(name) && /^\d+$/.test(text) ? `${name.slice(0, -3)}: ${span(+text)}` : (name ? name + ": " : "") + yes(text);
const bold = (fresh, text) => fresh ? h("b", { class: "fresh" }, text) : text;
// A row of "Now" is {name, what, from, fresh}
function nowRows(group, rows, fields) {
  const flat = fields.filter(f => f.group === group && f.plain), rest = fields.filter(f => f.group === group && !f.plain);
  const out = [];
  if (flat.length) out.push({ name: flat.length > 1 ? "in short" : flat[0].name, fresh: flat.some(freshField), title: flat.map(f => f.from.replace("state", "world/state")).join(", "),
    what: flat.map((f, n) => [n ? ", " : "", bold(f.values[0].fresh, told(flat.length > 1 ? f.name : "", f.values[0].text))]), from: flat.length > 1 ? "state" : flat[0].from });
  for (const f of rest) out.push({ name: f.name, fresh: freshField(f), from: f.from, what: [...f.values.map(v => bold(v.fresh, folded(told(v.name, v.text)))), ...f.ages.map(a => bold(a.fresh, (a.name ? a.name + " " : "") + span(a.ms) + (/^(here|music playing|for|away)$/.test(a.name) ? "" : " ago")))].map((v, n) => [n ? ", " : "", v]) });
  for (const r of rows.filter(r => r.group === group)) out.push({ name: r.name, what: bold(r.fresh, r.text), from: r.from, fresh: r.fresh });
  return out;
}
function nowTable(rows, fields) {
  return h("table", { class: "now" }, SentLib.GROUPS.filter(g => g !== "How to answer").map(g => {
    const all = nowRows(g, rows, fields);
    return all.length ? h("tbody", {}, all.map((r, n) => h("tr", {}, n ? "" : h("th", { rowspan: all.length }, g), h("td", { class: "name" }, r.name), h("td", { class: "what", title: r.title }, r.what, r.fresh ? newMark() : ""), h("td", { class: "from" }, fromTags(r.from))))) : "";
  }));
}
function momentPart(q, p) {
  const t = p.moment, why = t.rows.filter(r => r.group === "Why now"), shown = t.rows.filter(r => !["Why now", "Pictures"].includes(r.group)), ours = shown.filter(r => r.group === "How to answer");
  const things = t.lists.filter(l => !l.note), notes = t.lists.filter(l => l.note), size = ours.reduce((n, r) => n + r.letters, 0);
  return [
    t.why ? block("Why now", null, h("table", { class: "rows" }, h("tr", {}, h("td", { class: "what" }, h("b", {}, t.why.fresh || (t.why.began === "clock" ? "the clock" : "something changed")), t.why.events.length ? " (" + t.why.events.map(plain).join(", ") + ")" : "", why.length ? [". Sent as: ", why.map(r => "“" + r.text + "”")] : ". It isn't told why."), h("td", { class: "from" }, why.length ? fromTags(why[0].from) : "")))) : "",
    q.kind === "thought" || things.length ? block("What happened", things.length ? null : "nothing", things.map(l => listTable(q, l))) : "",
    shown.length > ours.length || t.fields ? block("Now", null, nowTable(shown, t.fields ? t.fields.rows : [])) : "",
    p.pictures.length || t.rows.some(r => r.group === "Pictures") ? block("Pictures", p.pictures.length ? `${p.pictures.length}, in the order they were sent` : "none", picturesSent(q, p)) : "",
    notes.length ? block("Kept from before", null, notes.map(l => listTable(q, l))) : "",
    ours.length ? h("details", { class: "part inner" }, h("summary", {}, h("b", {}, "How to answer"), h("span", {}, count(size, "letter")), fromTags("ours")), h("div", { class: "part-body" }, h("pre", {}, ours.map(r => r.text).join("\n")))) : "",
  ];
}
// The pictures as they were sent, each by its time. The record keeps none; of a step of the last 10 minutes this page may have them itself
function picturesSent(q, p) {
  const said = p.moment.rows.filter(r => r.group === "Pictures"), at = us => M.unix(us, null), strip = h("div", { class: "shots" });
  p.pictures.forEach((one, n) => {
    const cv = h("canvas", { width: 160, height: 120 }), box = h("figure", {}, past ? "" : cv, h("figcaption", {}, h("b", {}, `${n + 1}`), " ", one.ms == null ? "" : `${(one.ms / 1000).toFixed(1)} s before`, one.what ? h("span", {}, one.what) : ""));
    strip.append(box);
    const when = past ? null : at(one.us);
    if (when != null) fetch("/media/frame.jpg?at=" + Math.round(when)).then(async r => {
      const taken = +r.headers.get("X-Taken-At");
      if (r.status !== 200 || Math.abs(taken - when) > 1500) return cv.replaceWith(h("div", { class: "no-shot" }, "not kept here"));
      cv.getContext("2d").drawImage(await createImageBitmap(await r.blob()), 0, 0, 160, 120);
      cv.title = "the one kept here from " + clock(taken) + (Math.abs(taken - when) > 60 ? `, ${span(Math.abs(taken - when))} ${taken < when ? "before" : "after"} it` : "");
    }).catch(() => {});
  });
  return [said.map(r => h("table", { class: "rows" }, h("tr", {}, h("td", { class: "what" }, r.text), h("td", { class: "from" }, fromTags(r.from))))), past && p.pictures.length ? h("p", {}, "The record keeps the time of each, and no picture.") : "", strip];
}

// -- the column ---------------------------------------------------------------------------------------------------------------
function asSent(q) {
  return q.messages.map((m, n) => h("div", { class: "piece raw" }, h("div", { class: "piece-top" }, h("b", {}, `Message ${n + 1} of ${q.messages.length}`), h("span", {}, m.role), h("span", {}, count(m.letters, "letter"))), h("pre", {}, m.text == null ? "Its text isn't in the record any more." : m.text)))
    .concat(q.pictures ? h("p", {}, `Behind the last message: ${count(q.pictures, "picture")}. The record keeps none.`) : "");
}
function sums(q) {
  const of = [["world", "from world/state"], ["not", "NOT from world/state"], ["ours", "our own pages and words"], ["unknown", "source not known"]].filter(([k]) => q.sums[k] || k !== "unknown");
  return h("div", { class: "sums" }, h("div", { class: "stack", role: "img", "aria-label": of.map(([k, w]) => `${num(q.sums[k])} letters ${w}`).join(", ") }, of.map(([k]) => q.sums[k] ? h("i", { class: k, style: `flex:${q.sums[k]} 0 3px` }) : "")),
    of.map(([k, w]) => h("div", { class: "sum " + k }, h("i", {}), h("b", {}, num(q.sums[k])), " ", w)));
}
const pick = (on, words, title, act) => h("button", { class: on ? "on" : "", "aria-pressed": String(on), title, onclick: act }, words);
// A tab for each question that was asked in this step's time
function tabs(all, q) {
  const numbered = x => { const same = all.filter(y => y.kind === x.kind); return x.name + (same.length > 1 ? ` ${same.indexOf(x) + 1}` : ""); };
  return all.length < 2 ? "" : h("div", { class: "tabs" }, all.map(x => pick(x === q, [numbered(x), " ", h("span", { class: "mono" }, clock(x.at))], x.kind === "thought" ? "The thought itself" : "Asked beside this thought, as a question of its own", () => { sentPick = x.id; again(); })));
}
const noWords = q => q.withheld ? WITHHELD[q.withheld] || "Its words are left out: " + plain(q.withheld) + "." : q.tooLong ? "It is too long to show here." : q.messages.length ? "A part of its text isn't in the record any more." : "The record has it without its words.";
function sentColumn(all, q) {
  const pictures = q.pictures = (q.parts.find(p => p.pictures) || { pictures: [] }).pictures.length;
  return h("section", { class: "col in" },
    h("div", { class: "in-top" }, h("h3", { title: q.model }, "In: exactly what " + (/^qwen/i.test(q.model || "") ? "Qwen" : "the model") + " was sent"), h("span", { class: "of" }, [count(q.messages.length, "message"), count(q.letters, "letter"), pictures ? count(pictures, "picture") : "no picture"].join(", ")),
      h("span", { class: "pair" }, pick(!sentRaw, "Formatted", null, () => { sentRaw = false; again(); }), pick(sentRaw, "As sent", "The messages one after the other, nothing changed", () => { sentRaw = true; again(); }))),
    tabs(all, q), q.missing || !q.messages.length ? h("p", { class: "say-so" }, noWords(q)) : "",
    q.messages.length ? sentRaw ? asSent(q) : [sums(q), h("div", { class: "parts" }, q.parts.map((p, n) => partRow(q, p, n === q.parts.length - 1)))] : "");
}
function inColumn(m) {
  if (m.kind !== "step") return retold(m, null);
  const r = stepRecord(m);
  if (r.live) return retold(m, "This is our own telling of what it had. The page moves on with each step: hold this one to read what was really sent.", h("button", { class: "show", onclick: () => { hold(); picked = { kind: "step", id: m.id }; render(); } }, "Show exactly what was sent"));
  if (r.why) return retold(m, r.why + " Below is our own telling of what it had.");
  if (!r.got) return retold(m, "Reading what was sent, from the robot's record of the day… Until it is here, this is our own telling of what it had.");
  const all = SentLib.questions(r.got, m.id), own = all.find(q => q.kind === "thought");
  if (!own) return retold(m, "The record doesn't have what this step was sent. Below is our own telling of what it had.");
  const q = all.find(x => x.id === sentPick) || own;
  return q === own && !own.messages.length ? retold(m, noWords(own) + " Below is our own telling of what it had.", null, tabs(all, q)) : sentColumn(all, q);
}

// -- our own telling, from what the bus gave ------------------------------------------------------------------------------------
const NEAR_MS = 4000;             // a picture further from the moment is not the one it had
function picture(m) {
  if (past) return h("p", {}, m.kind === "step" ? m.made.raw && m.made.raw.seen_at_us ? `It was shown a picture, taken at ${clock(m.had.seen)}. The record keeps none.` : "It was shown no picture." : "The record keeps no picture.");
  const cv = h("canvas", { width: 640, height: 480 }), cap = h("figcaption", {}, "looking for the picture it had…"), g = cv.getContext("2d");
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
  return h("figure", { class: "seen" }, cv, cap);
}
function heardRow(x) {
  return h("div", { class: "answer", title: x.id }, go({ open: "line", id: x.id }, x.text ? "“" + x.text + "”" : "a line, its words not kept"),
    h("span", {}, x.unknown ? x.unknown : x.called ? "for it: " + (WHY_FOR[x.why] || plain(x.why) || "no reason given") : "not for it" + (x.score != null ? `: scored ${x.score.toFixed(2)}` : ""),
      x.by ? `; step ${x.by.step ? MomentsLib.number(x.by.step) : "?"} judged it ${x.by.for_me ? "was" : "was not"} for it` : "", x.who ? `; said by ${x.who}` : ""));
}
const BY = { heard: "heard", judged: "judged", said: "it said", did: "it did", room: "in the room" };
// The words of a line, by its id, from the list itself or from what was heard: a judgement names the line, and nobody knows it by that
function lineSaid(ref) {
  const all = from(), told = all.happened.find(e => e.heard && e.ref === ref);
  return told && told.heard.words || (all.lines.has(ref) ? all.heard(ref, past ? [] : words.items).text : null);
}
function happenedWords(e) {
  const t = MomentsLib.tell(e);
  if (e.judged) {
    const said = e.ref && lineSaid(e.ref), c = e.judged;
    return Object.assign(t, { quote: said || null, words: [said ? null : "a line whose words aren't here", (c.open ? "was for it" : "was not for it") + (c.why ? ": " + (WHY_FOR[c.why] || plain(c.why)) : "")].filter(Boolean) });
  }
  const of = e.said && e.said.answers && lineSaid(e.said.answers);
  if (of) t.words = t.words.map(w => w.startsWith("answers line ") ? "answers “" + of + "”" : w);
  return t;
}
function happenedRow(e) {
  const t = happenedWords(e), all = from(), known = t.open && (t.open.open === "line" ? all.lines.has(t.open.id) : all.outcomes.has(t.open.id) || all.requests.has(t.open.id)), first = t.quote ? "“" + t.quote + "”" : t.words[0];
  return h("div", { class: "hap", title: `entry ${e.n}` + (e.ref ? ", " + e.ref : "") }, h("span", {}, clock(e.at) + "  " + BY[t.by]),
    h("div", {}, known ? go(t.open, first) : first, h("span", {}, (t.quote ? t.words : t.words.slice(1)).map(w => ", " + w).join(""))));
}
function fact(v) { return v.text === "yes" ? v.name : v.text === "no" ? v.name + ": no" : (v.name ? v.name + ": " : "") + plain(v.text); }
// The same rows as the exact view has, from world/state itself. An id says nothing to a reader, so it is left out here
const ID = /(^|[\s,(])(?=[\w.-]*\d)(?:[a-z]+-)*[0-9a-f]{7,}[\w.-]*(?=$|[\s,;)])/g;
const noIds = text => text.replace(ID, "$1").replace(/ {2,}/g, " ").replace(/ ,/g, ",").trim();
function retoldFields(facts) {
  return facts.map(r => {
    const f = SentLib.fieldOf(r.name), values = r.values.map(v => ({ name: v.name, text: noIds(v.text), fresh: !!v.changed && noIds(v.text) !== "" })).filter(v => v.text);
    return { group: f.group, name: r.name.replace(/^(self|signals) /, ""), field: f.field, from: f.from, plain: values.length === 1 && !values[0].name && values[0].text.length < 30 && !r.ages.length, values, ages: r.ages.map(a => ({ name: a.name, ms: a.ms, fresh: false })) };
  }).filter(f => f.values.length || f.ages.length);
}
// A long value is folded behind its beginning
const LONG = 220;
const folded = text => text.length <= LONG + 40 ? text : h("details", { class: "long" }, h("summary", {}, text.slice(0, LONG).replace(/\s\S*$/, ""), " …"), text.slice(text.slice(0, LONG).replace(/\s\S*$/, "").length));
function retold(m, words, button, top) {
  const d = m.had, row = (e, what) => h("tr", {}, h("td", { class: "when" }, h("span", { class: "mono" }, clock(e.at)), h("span", {}, what)));
  const happened = d.happened ? d.happened.entries.map(e => {
    const t = happenedWords(e), all = from(), known = t.open && (t.open.open === "line" ? all.lines.has(t.open.id) : all.outcomes.has(t.open.id) || all.requests.has(t.open.id)), first = t.quote ? "“" + t.quote + "”" : t.words[0], one = row(e, BY[t.by]);
    one.title = `entry ${e.n}` + (e.ref ? ", " + e.ref : "");
    one.append(h("td", { class: "what" }, known ? go(t.open, first) : first, (t.quote ? t.words : t.words.slice(1)).map(w => ", " + w).join("")), h("td", { class: "from" }, fromTags("state.happened")));
    return one;
  }) : null;
  return h("section", { class: "col in" }, h("div", { class: "in-top" }, h("h3", {}, "In: what it had, as we tell it")), top || "",
    words ? h("p", { class: "say-so" }, words, button ? h("span", {}, button) : "") : "",
    d.cause ? block("Why now", null, d.cause.open ? go(d.cause, d.cause.text) : h("span", { title: d.cause.id }, d.cause.text)) : "",
    m.kind === "line" && d.happened && d.heard[0] && !d.happened.entries.some(e => e.ref === m.id && e.heard) ? block("It heard", null, heardRow(d.heard[0])) : "",
    happened ? block("What happened", (happened.length ? count(happened.length, "thing") : "nothing new") + (d.happened.exact ? "" : ", by time"), h("table", { class: "rows", title: d.happened.exact ? "The entries of pai-world's list that it read" : "By time: this build doesn't say how far it had read" }, happened)) : [
      block("It heard", d.heard.length ? null : "nothing new", d.heard.map(heardRow)),
      block("Since the moment before", d.events.length ? null : "nothing happened", d.events.length ? h("div", {}, d.events.map(e => plain(e.kind) + (e.n > 1 ? " ×" + e.n : "")).join(", ")) : "")],
    block("Now", d.facts.length ? null : "nothing from pai-world yet", nowTable([], retoldFields(d.facts))),
    block(m.kind === "step" ? "Picture" : "Camera", null, picture(m)));
}
