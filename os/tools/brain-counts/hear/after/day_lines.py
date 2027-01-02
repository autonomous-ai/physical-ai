#!/usr/bin/env python3
"""day_lines.py FOLDER…     day_lines.py --test
From a record of a day: one row for each heard line, numbers, codes and the line's id. No word of anybody's, no clock time, no id of a face or a person.
A voice's number on the lamp is the host's clock at the moment the voice was first told apart, so it isn't printed: voices are numbered 1, 2, 3 in each FOLDER, in the order they come, and a number means nothing outside it. Where a later line puts an earlier one's voice right, that one is printed.
Only heard lines are printed (an id of 16 random hex, "-line-" and a count, which holds no time). Typed lines are left out, as their id holds the clock; so is any id of another shape.
FOLDER has hearing_line.jsonl and call_verdict.jsonl (rows with payload_b64), or a bus.jsonl; each may be .gz. Rows go to stdout, tab-separated:
  line    the line's id
  db      loudest over the room's own quiet (`sound.over_room_db`)
  faced   somebody was turned to the lamp as it was said, not surely the speaker
  seen    the eyes saw who said it (a face is named on the line)
  voice   which voice of that folder, as last told
  put_right  the voice first told for the line was put right later
  open    the line was for the lamp, by the judge's settled verdict; why: what opened it
  said_to whom it was said to, where it wasn't for the lamp
"-" is a gap. The reader's mark, right or wrong, is laid beside by line id; it isn't made here."""
import base64, gzip, json, os, re, sys
TOPICS = ("hearing/line", "call/verdict")
HEARD = re.compile(r"[0-9a-f]{16}-line-[0-9]{1,12}")
HEAD = ("line", "db", "faced", "seen", "voice", "put_right", "open", "why", "said_to")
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
    L, V, now, first = {}, {}, {}, {}
    for t, b, line in M:
        if t == "hearing/line":
            for x in b.get("voices") or []: now[x.get("of")] = x.get("voice")   # known better later (contract 0.512); no number: like nobody's
            if b.get("final"): L[line] = b; first.setdefault(line, (b.get("sound") or {}).get("voice"))   # said again once it is read better: the last one counts
        elif b.get("settled"): V[line] = b
    yes = lambda x: "yes" if x else "no"
    gap = lambda x: "-" if x is None else str(x)
    def number(x): return str(x) if isinstance(x, int) else "-"
    def code(x): return x if isinstance(x, str) and re.fullmatch(r"[a-z_]{1,24}", x) else "-"
    rows, voices = [], {}
    def nth(x): return str(voices.setdefault(x, len(voices) + 1)) if isinstance(x, int) else "-"
    for line, b in L.items():
        if not HEARD.fullmatch(line) or not (b.get("words") or b.get("words_unknown")): continue
        s, v = b.get("sound") or {}, V.get(line)
        called = (v or {}).get("called") or {}
        rows.append((line, number(s.get("over_room_db")), yes(b.get("faced")), yes(b.get("face")), nth(now[line] if line in now else s.get("voice")),
                     yes((now[line] if line in now else s.get("voice")) != first[line]),
                     gap(None if v is None else yes(called.get("open"))), code(called.get("why")), code((v or {}).get("said_to"))))
    return rows
def test():
    said, clock = "a secret sentence", 86400123456
    n = lambda k: f"0123456789abcdef-line-{k}"
    line = lambda i, **b: ("hearing/line", dict(line=i, final=True, words=said, start_us=1767300000000000, **b), i)
    verdict = lambda i, **b: ("call/verdict", dict(line=i, settled=True, at_us=1767300001000000, **b), i)
    typed = "typed-712-6a1f3c09b2e40"
    M = [line(n(1), faced=True, face="f7", sound=dict(over_room_db=21, voice=clock)), verdict(n(1), called=dict(open=True, why="name")),
         line(typed, sound=dict(voice=clock + 1)), verdict(typed, called=dict(open=True, why="typed")),
         line(n(2), sound=dict(voice=clock + 9000000)), verdict(n(2), called=dict(open=False), said_to="person"), line(n(3), sound=dict(voice=clock)), line(n(4)),
         ("hearing/line", dict(line=n(5), final=True), n(5)), ("hearing/line", dict(line=n(6), final=False, words=said), n(6))]
    R = table(M)
    assert R == [(n(1), "21", "yes", "yes", "1", "no", "yes", "name", "-"), (n(2), "-", "no", "no", "2", "no", "no", "-", "person"),
                 (n(3), "-", "no", "no", "1", "no", "-", "-", "-"), (n(4), "-", "no", "no", "-", "no", "-", "-", "-")], R
    text = "\n".join("\t".join(r) for r in R)
    assert all(x not in text for x in (said, "1767", str(clock)[:6], "f7", "typed", "6a1f"))
    later = line(n(2), sound=dict(voice=clock + 5), voices=[dict(of=n(1), voice=clock + 5), dict(of=n(3))])
    assert [r[4] for r in table([line(n(1), sound=dict(voice=clock)), line(n(3), sound=dict(voice=clock)), later])] == ["1", "-", "1"]
    assert [r[5] for r in table([line(n(1), sound=dict(voice=clock)), line(n(3), sound=dict(voice=clock)), later])] == ["yes", "yes", "no"]
    assert table([line(n(7)), verdict(n(7), called=dict(open=False, why=said), said_to=said)])[0][6:] == ("no", "-", "-")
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
