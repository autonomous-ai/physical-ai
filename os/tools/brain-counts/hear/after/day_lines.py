#!/usr/bin/env python3
"""day_lines.py FOLDER…     day_lines.py --test
From a record of a day: one row for each heard line, numbers, codes and the line's id. No word of anybody's, no clock time, no id of a face or a person.
FOLDER has hearing_line.jsonl and call_verdict.jsonl (rows with payload_b64), or a bus.jsonl; each may be .gz. Rows go to stdout, tab-separated:
  line    the line's id
  db      loudest over the room's own quiet (`sound.over_room_db`)
  faced   somebody was turned to the lamp as it was said, not surely the speaker
  seen    the eyes saw who said it (a face is named on the line)
  voice   the voice's number
  open    the line was for the lamp, by the judge's settled verdict; why: what opened it
  said_to whom it was said to, where it wasn't for the lamp
"-" is a gap. The reader's mark, right or wrong, is laid beside by line id; it isn't made here."""
import base64, gzip, json, os, re, sys
TOPICS = ("hearing/line", "call/verdict")
HEAD = ("line", "db", "faced", "seen", "voice", "open", "why", "said_to")
def lines_of(p):
    with (gzip.open if p.endswith(".gz") else open)(p, "rt") as f:
        yield from f
def one(d, n):
    return next((os.path.join(d, n + e) for e in ("", ".gz") if os.path.exists(os.path.join(d, n + e))), None)
def read(d):
    """(topic, body) in the order recorded, and how many rows couldn't be read"""
    out, bad = [], 0
    files = [(t, one(d, t.replace("/", "_") + ".jsonl")) for t in TOPICS]
    if not all(p for _, p in files):
        bus = one(d, "bus.jsonl")
        if not bus: sys.exit(f"{d}: needs {' and '.join(t.replace('/', '_') + '.jsonl' for t in TOPICS)}, or bus.jsonl")
        files = [(None, bus)]
    for topic, p in files:
        for row in lines_of(p):
            if topic is None and not any(t in row for t in TOPICS): continue
            try:
                m = json.loads(row)
                t, b = (topic, json.loads(base64.b64decode(m["payload_b64"]))) if topic else (m["t"], m["b"])
                if t in TOPICS: out.append((t, b, b["line"]))
            except (ValueError, KeyError, TypeError): bad += 1
    return out, bad
def table(M):
    L, V = {}, {}
    for t, b, line in M:
        if t == "hearing/line":
            if b.get("final"): L[line] = b   # said again once it is read better: the last one counts
        elif b.get("settled"): V[line] = b
    yes = lambda x: "yes" if x else "no"
    gap = lambda x: "-" if x is None else str(x)
    def number(x): return str(x) if isinstance(x, int) else "-"
    def code(x): return x if isinstance(x, str) and re.fullmatch(r"[a-z_]{1,24}", x) else "-"
    rows = []
    for line, b in L.items():
        if not b.get("words") and not b.get("words_unknown"): continue
        s, v = b.get("sound") or {}, V.get(line)
        called = (v or {}).get("called") or {}
        rows.append((line if re.fullmatch(r"[\w-]{1,80}", line) else "?", number(s.get("over_room_db")), yes(b.get("faced")), yes(b.get("face")), number(s.get("voice")),
                     gap(None if v is None else yes(called.get("open"))), code(called.get("why")), code((v or {}).get("said_to"))))
    return rows
def test():
    said = "a secret sentence"
    line = lambda n, **b: ("hearing/line", dict(line=n, final=True, words=said, start_us=1767300000000000, **b), n)
    verdict = lambda n, **b: ("call/verdict", dict(line=n, settled=True, at_us=1767300001000000, **b), n)
    M = [line("ab-line-1", faced=True, face="f7", sound=dict(over_room_db=21, voice=3)), verdict("ab-line-1", called=dict(open=True, why="name")),
         line("ab-line-2", sound={}), verdict("ab-line-2", called=dict(open=False), said_to="person"), line("ab-line-3"),
         ("hearing/line", dict(line="ab-line-4", final=True), "ab-line-4"), ("hearing/line", dict(line="ab-line-5", final=False, words=said), "ab-line-5")]
    R = table(M)
    assert R == [("ab-line-1", "21", "yes", "yes", "3", "yes", "name", "-"), ("ab-line-2", "-", "no", "no", "-", "no", "-", "person"), ("ab-line-3", "-", "no", "no", "-", "-", "-", "-")], R
    text = "\n".join("\t".join(r) for r in R)
    assert said not in text and "1767" not in text and "f7" not in text
    assert table([line("ab-line-6"), verdict("ab-line-6", called=dict(open=False, why=said), said_to=said)])[0][5:] == ("no", "-", "-")
    print("test: all as it should be")
def main():
    if "--test" in sys.argv: return test()
    if len(sys.argv) < 2: sys.exit(__doc__)
    print("\t".join(HEAD))
    for d in sys.argv[1:]:
        M, bad = read(d.rstrip("/"))
        R = table(M)
        for r in R: print("\t".join(r))
        print(f"{len(R)} lines, {bad} rows not read", file=sys.stderr)
if __name__ == "__main__": main()
