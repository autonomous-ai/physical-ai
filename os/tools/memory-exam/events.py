"""From the log, what the lamp of S+B would have handed its memory, in order. events.py LEAN HEARD WHOSE OUT; prints counts alone.
Each: {"at", "op": append|found|remember|note|wish|wish_back, "rows": [ids], ...}."""
import collections, gzip, json, re, sys
LEAN, HEARD, WHOSE, OUT = sys.argv[1:5]
H = json.load(open(HEARD)); whose = {}
for line in open(WHOSE):
    r = json.loads(line); whose[r["line"]] = r["whose"]
C = collections.Counter(); out = []; calls = {}; answers = collections.defaultdict(dict); notes = []
def labelled(line):
    m = re.match(r"\s*(?:[-*]\s*)?(?:\*\*)?([A-Za-z_ ]{2,24})(?:\*\*)?:\s*(.*)$", line)
    return m and (m[1].strip().lower(), m[2])
def one_line(text, most=280):
    return " ".join(text.split())[:most].strip()
def note_of(rest):
    """As record.rs takes a note apart: today, to keep (its picture isn't in the log), or about somebody (the lamp drops that)."""
    what, args = rest, {}
    if "{" in rest:
        what = rest[:rest.index("{")]
        try: args = json.loads(rest[rest.index("{"):])
        except ValueError: return None, "args"
    what = what.strip()
    if "about" in args or what.lower().startswith("about them:"): return None, "retired"
    keep = what.lower().startswith("to keep:")
    for head in ("to keep:", "today:"):
        if what.lower().startswith(head): what = what[len(head):].strip(); break
    if what.strip(" .").lower() in ("", "none", "nothing"): return None, "empty"
    more = str(args.get("text") or "").strip()
    return one_line(f"{what}: {more}" if more else what), "keep" if keep else "today"
for line in gzip.open(LEAN, "rt"):
    r = json.loads(line); by, k, f, W = r["by"], r["what"], r["facts"], r.get("words") or {}
    if by == "stream" and k == "answered" and W.get("text"): answers[r["id"]][f.get("round")] = W["text"]
    elif by == "act" and k == "turn" and f["kind"] == "note": notes.append((r["at_ms"], r["id"], f["cause"]))
    elif by == "talker" and k == "answered":
        for c in W.get("calls") or []: calls[(r["id"], c.get("id"))] = calls[(r["id"], c.get("name"))] = c
    elif by == "talker" and k == "result" and f["call"] in ("remember", "correct", "from_now_on", "not_any_more"):
        ok = (W.get("result") or {}).get("ok"); c = calls.get((r["id"], f["call"])); C[f"{f['call']} ok={ok}"] += 1
        if not c or ok is False: continue
        text = (c.get("args") or {}).get("text")
        if f["call"] in ("remember", "correct") and text: out.append({"at": r["at_ms"], "op": "remember", "text": text, "rows": [r["id"]]})
        elif f["call"] == "from_now_on" and text: out.append({"at": r["at_ms"], "op": "wish", "text": text, "rows": [r["id"]]})
    elif by == "talker" and k == "ended":
        if r.get("withheld"): C["withheld"] += 1; continue
        said = W.get("sent") or "" if f["said"] else ""
        if f["cause"] == "line":
            if f["quiet"] == "superseded" and not W.get("acts"): C["superseded, kept with the next"] += 1; continue
            ids = [*(f.get("also") or []), f["cause_id"]]
            heard = [H[i]["words"] for i in ids if H.get(i, {}).get("words")]
            if not heard: C["line without words, not kept"] += 1; continue
            out.append({"at": r["at_ms"], "op": "append", "heard": "\n".join(heard), "said": said.strip(), "rows": [*ids, r["id"]], "line": f["cause_id"], "whose": whose.get(f["cause_id"])})
        elif f.get("answers") and said.strip():
            out.append({"at": r["at_ms"], "op": "found", "line": f["answers"], "text": said.strip(), "rows": [r["id"]]})
seen = collections.Counter()
for at, ask, cause in sorted(notes):
    texts = answers.get(cause) or {}
    told = [note_of(m[1]) for t in ([texts[max(texts, key=lambda x: x or 0)]] if texts else []) for m in map(labelled, t.splitlines()) if m and m[0] == "note"]
    told = [(x, kind) for x, kind in told if x or C.update([f"note dropped: {kind}"])]
    n = seen[cause]; seen[cause] += 1
    if n >= len(told): C["note's words not found"] += 1; continue
    text, kind = told[n]; C[f"note {kind}"] += 1
    if kind == "today": out.append({"at": at, "op": "note", "text": text, "id": ask, "cause": cause, "rows": [cause, ask]})
# The lamp keeps what it looked up as soon as the line it was for is kept, and not before.
kept_at = {e["line"]: e["at"] for e in out if e["op"] == "append"}
for e in out:
    if e["op"] == "found" and kept_at.get(e["line"], 0) > e["at"]: e["at"] = kept_at[e["line"]]; C["found before its line was kept, waited"] += 1
out.sort(key=lambda e: (e["at"], e["op"] == "found"))
with open(OUT, "w") as to:
    for e in out: to.write(json.dumps(e, ensure_ascii=False) + "\n")
print(len(out), collections.Counter(e["op"] for e in out)); print(dict(C)); print("whose", collections.Counter(e.get("whose") for e in out if e["op"] == "append"))
