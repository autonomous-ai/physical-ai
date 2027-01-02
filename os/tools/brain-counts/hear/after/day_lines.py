#!/usr/bin/env python3
"""day_lines.py FOLDER…     day_lines.py --test
From a record of a day: one row for each heard line, numbers, codes and the line's id. No word of anybody's, no clock time, no id of a face or a person.
A voice's number on the lamp is the host's clock at the moment the voice was first told apart, so it isn't printed: voices are numbered 1, 2, 3 in each FOLDER, in the order they come, and a number means nothing outside it. Where a later line puts an earlier one's voice right, that one is printed.
Only heard lines are printed (an id of 16 random hex, "-line-" and a count, which holds no time). Typed lines are left out, as their id holds the clock; so is any id of another shape.
FOLDER has hearing_line.jsonl and call_verdict.jsonl (rows with header and payload_b64), or a bus.jsonl; each may be .gz or .xz. The hearing itself knows no face: who was seen saying a line and whether somebody was turned to the lamp are in world_state.jsonl (also looked for in fast/), which holds words and names; only those two facts are taken from it, by the line's id. For the face's size and the seconds, also humans_faces_tracked.jsonl and speaker_played.jsonl; without them, or without a row's header, those columns are gaps. Rows go to stdout, tab-separated:
  line    the line's id
  db      loudest over the room's own quiet (`sound.over_room_db`)
  faced   somebody was turned to the lamp as it was said, not surely the speaker; "-" where world/state has nothing of the line
  seen    the eyes saw who said it (a face is named for the line); "-" likewise
  voice   which voice of that folder, as last told
  put_right  the voice first told for the line was put right later
  open    the line was for the lamp, by the judge's settled verdict; why: what opened it
  said_to whom it was said to, where it wasn't for the lamp
  face_h  height of the face of whoever was seen saying it, as a share of the picture's height (the middle of the looks during the line)
  big_h   the same of the largest face in view during the line, whoever spoke
  since_lamp_s  seconds from the last sound that left the lamp's speaker to the line's beginning; 0 if it sounded as the line began or after; "-" if none before in the folder
"-" is a gap. The reader's mark, right or wrong, is laid beside by line id; it isn't made here."""
import base64, collections, gzip, json, lzma, os, re, sys
TOPICS = ("hearing/line", "call/verdict")
ALSO = ("world/state", "humans/faces/tracked", "speaker/played")   # wanted, not needed
HEARD = re.compile(r"[0-9a-f]{16}-line-[0-9]{1,12}")
HEAD = ("line", "db", "faced", "seen", "voice", "put_right", "open", "why", "said_to", "face_h", "big_h", "since_lamp_s")
def lines_of(p):
    with (gzip.open if p.endswith(".gz") else lzma.open if p.endswith(".xz") else open)(p, "rt", errors="replace") as f:
        yield from f
def until_broken(p, bad, what):
    """a packed file cut off while it was written ends there, and is counted"""
    try: yield from lines_of(p)
    except (EOFError, OSError, lzma.LZMAError) as e: bad[(what, type(e).__name__, "the file ends here")] += 1
def one(d, n):
    return next((os.path.join(d, s, n + e) for s in ("", "fast") for e in ("", ".gz", ".xz") if os.path.exists(os.path.join(d, s, n + e))), None)
def of_world(b):
    """of a world/state, only who was seen saying which line and whether somebody was turned to the lamp: no word, no name"""
    small = lambda x: {"face": x.get("face"), "faced": x.get("faced") is True}
    entries = (b.get("happened") or {}).get("entries") or []
    open_ = (b.get("signals") or {}).get("line") or {}
    return {"over": {e.get("ref"): small(e["heard"]) for e in entries if isinstance(e.get("heard"), dict)},
            "open": {open_["line"]: small(open_)} if open_.get("line") else {}}
def read(d):
    """(topic, body, line or None, the row's own time in the lamp's µs or None) in the order recorded, and how many rows couldn't be read"""
    out, bad = [], collections.Counter()   # of rows not read: (topic, what was wrong)
    name = lambda t: t.replace("/", "_") + ".jsonl"
    files = [(t, one(d, name(t))) for t in TOPICS + ALSO]
    if not all(p for t, p in files if t in TOPICS):
        files = [(None, one(d, "bus.jsonl"))]
        if not files[0][1]: sys.exit(f"{d}: needs {' and '.join(map(name, TOPICS))}, or bus.jsonl")
    for topic, p in files:
        if not p: continue
        for row in until_broken(p, bad, topic or "bus"):
            if topic is None and not any(t in row for t in TOPICS + ALSO): continue
            try:
                m = json.loads(row)
                if "declaration" in m and "header" not in m and "payload_b64" not in m: continue   # a recorder's first line: what the topic is
                if topic: t, b = topic, json.loads(base64.b64decode(m["payload_b64"]))
                else:
                    t = m.get("t") or m["header"]["topic"]
                    b = m["b"] if "b" in m else json.loads(base64.b64decode(m["payload_b64"]))
                if not isinstance(b, dict): raise TypeError("not an object")
                if t in TOPICS: out.append((t, b, b["line"], None))
                elif t == "world/state": out.append((t, of_world(b), None, None))
                elif t in ALSO: out.append((t, b, None, (m.get("header") or {}).get("at_us")))
            except Exception as e:
                bad[(topic or next((t for t in TOPICS + ALSO if t in row), "?"), type(e).__name__, "whole" if row.endswith("\n") else "cut off")] += 1
    return out, bad
def table(M, bad=None):
    L, V, now, first = {}, {}, {}, {}
    looks, played, over, opened = [], [], {}, {}
    bad = collections.Counter() if bad is None else bad
    for t, b, line, at in M:
        try:
            if t == "world/state":
                over.update(b["over"]); opened.update(b["open"])
            elif t == "humans/faces/tracked":
                if at is not None: looks.append((at, {f.get("id"): f["ymax"] - f["ymin"] for f in b.get("faces") or []}))
            elif t == "speaker/played":
                if isinstance(b.get("start_us"), int) and isinstance(b.get("end_us"), int): played.append((b["start_us"], b["end_us"]))
            elif t == "hearing/line":
                for x in b.get("voices") or []: now[x.get("of")] = x.get("voice")   # known better later (contract 0.512); no number: like nobody's
                if b.get("final"): L[line] = b; first.setdefault(line, (b.get("sound") or {}).get("voice"))   # said again once it is read better: the last one counts
            elif b.get("settled"): V[line] = b
        except Exception as e: bad[(t, type(e).__name__, "odd shape")] += 1
    yes = lambda x: "yes" if x else "no"
    gap = lambda x: "-" if x is None else str(x)
    def number(x): return str(x) if isinstance(x, int) else "-"
    def code(x): return x if isinstance(x, str) and re.fullmatch(r"[a-z_]{1,24}", x) else "-"
    def middle(xs): return f"{sorted(xs)[len(xs) // 2]:.2f}" if xs else "-"
    def sizes(b, face):
        # a heard line has no end: it is its start and how long the speech went on (`sound.for_ms`)
        a, for_ms = b.get("start_us"), (b.get("sound") or {}).get("for_ms")
        if not isinstance(a, int): return "-", "-"
        seen = [f for at, f in looks if a <= at <= a + 1000 * (for_ms if isinstance(for_ms, int) else 0)]
        return middle([f[face] for f in seen if face in f]), middle([max(f.values()) for f in seen if f])
    def since(b):
        a = b.get("start_us")
        before = [end for start, end in played if isinstance(a, int) and start <= a]
        return f"{max(0, a - max(before)) / 1e6:.1f}" if before else "-"
    rows, voices = [], {}
    def nth(x): return str(voices.setdefault(x, len(voices) + 1)) if isinstance(x, int) else "-"
    def one_row(line, b):
        if not HEARD.fullmatch(line) or not (b.get("words") or b.get("words_unknown")): return
        s, v = b.get("sound") or {}, V.get(line)
        called = (v or {}).get("called") or {}
        w = over.get(line) or opened.get(line)   # as HearingLine::as_seen_in: what is over counts before what was open
        face = b.get("face") or (w or {}).get("face")
        faced = yes(b.get("faced") or w["faced"]) if w else ("yes" if b.get("faced") else "-")
        rows.append((line, number(s.get("over_room_db")), faced, "yes" if face else ("no" if w else "-"), nth(now[line] if line in now else s.get("voice")),
                     yes((now[line] if line in now else s.get("voice")) != first[line]),
                     gap(None if v is None else yes(called.get("open"))), code(called.get("why")), code((v or {}).get("said_to")), *sizes(b, face), since(b)))
    for line, b in L.items():
        try: one_row(line, b)
        except Exception as e: bad[("hearing/line", type(e).__name__, "odd shape")] += 1
    return rows
def test():
    said, clock = "a secret sentence", 86400123456
    n = lambda k: f"0123456789abcdef-line-{k}"
    # as a real heard line is written (its shape alone): no end, no face; how long it was is in `sound.for_ms`
    def real(i, start=1767300000000000, for_ms=1400, sound=None, **b):
        return dict(line=i, final=True, called=dict(open=False), start_us=start, words=said, sound=dict(for_ms=for_ms, heard_by="server", **(sound or {})), opened="person", **b)
    line = lambda i, **b: ("hearing/line", real(i, **b), i)
    verdict = lambda i, **b: ("call/verdict", dict(line=i, settled=True, at_us=1767300001000000, **b), i)
    typed = "typed-712-6a1f3c09b2e40"
    M = [line(n(1), faced=True, face="f7", sound=dict(over_room_db=21, voice=clock)), verdict(n(1), called=dict(open=True, why="name")),
         line(typed, sound=dict(voice=clock + 1)), verdict(typed, called=dict(open=True, why="typed")),
         line(n(2), sound=dict(voice=clock + 9000000)), verdict(n(2), called=dict(open=False), said_to="person"), line(n(3), sound=dict(voice=clock)), line(n(4)),
         ("hearing/line", dict(line=n(5), final=True), n(5)), ("hearing/line", dict(line=n(6), final=False, words=said), n(6))]
    M = [m + (None,) for m in M]
    R = table(M)
    gaps = ("-", "-", "-")
    assert R == [(n(1), "21", "yes", "yes", "1", "no", "yes", "name", "-") + gaps, (n(2), "-", "-", "-", "2", "no", "no", "-", "person") + gaps,
                 (n(3), "-", "-", "-", "1", "no", "-", "-", "-") + gaps, (n(4), "-", "-", "-", "-", "no", "-", "-", "-") + gaps], R
    text = "\n".join("\t".join(r) for r in R)
    assert all(x not in text for x in (said, "1767", str(clock)[:6], "f7", "typed", "6a1f"))
    T = lambda rows: table([m + (None,) for m in rows])
    later = line(n(2), sound=dict(voice=clock + 5), voices=[dict(of=n(1), voice=clock + 5), dict(of=n(3))])
    assert [r[4] for r in T([line(n(1), sound=dict(voice=clock)), line(n(3), sound=dict(voice=clock)), later])] == ["1", "-", "1"]
    assert [r[5] for r in T([line(n(1), sound=dict(voice=clock)), line(n(3), sound=dict(voice=clock)), later])] == ["yes", "yes", "no"]
    assert T([line(n(7)), verdict(n(7), called=dict(open=False, why=said), said_to=said)])[0][6:9] == ("no", "-", "-")
    face = lambda at, **h: ("humans/faces/tracked", dict(faces=[dict(id=i, ymin=0.1, ymax=0.1 + v) for i, v in h.items()]), None, at)
    sound = lambda a, z: ("speaker/played", dict(of="x", start_us=a, end_us=z), None, z)
    spoken = lambda i, a, **b: ("hearing/line", real(i, a, 2000, **b), i, None)
    R = table([sound(1_000_000, 3_000_000), face(9_000_000, f1=0.2, f2=0.4), face(10_000_000, f1=0.3), sound(20_000_000, 21_000_000),
               spoken(n(1), 8_500_000, face="f1"), spoken(n(2), 20_500_000), spoken(n(3), 500_000)])
    assert [r[9:] for r in R] == [("0.30", "0.40", "5.5"), ("-", "-", "0.0"), ("-", "-", "-")], R
    state = lambda b: ("world/state", of_world(b), None, None)
    heard = lambda i: spoken(i, 8_500_000)
    W = state({"signals": {"line": {"line": n(2), "face": "f1", "faced": False, "words": said}},
               "happened": {"entries": [{"ref": n(1), "heard": {"face": "f2", "faced": True, "words": said, "name": "Ann"}}, {"ref": "other"}]}})
    R = table([heard(n(1)), heard(n(2)), heard(n(3)), face(9_000_000, f1=0.2, f2=0.4), W])
    assert [(r[2], r[3], r[9]) for r in R] == [("yes", "yes", "0.40"), ("no", "yes", "0.20"), ("-", "-", "-")], R
    assert said not in str(W) and "Ann" not in str(W)
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        pack = lambda b: json.dumps({"header": {"at_us": 1}, "payload_b64": base64.b64encode(json.dumps(b).encode()).decode()})
        odd = [said, [said], 5, None, {"line": [said], "final": True}, {"line": said, "final": True, "sound": said}]
        for name, extra in (("hearing_line", [real(n(1))]), ("call_verdict", []), ("world_state", []), ("humans_faces_tracked", []), ("speaker_played", [])):
            with open(os.path.join(d, name + ".jsonl"), "w") as f:
                f.write("\n".join([pack(b) for b in odd + extra] + [json.dumps([said]), "5"]) + "\n")
        M2, bad = read(d)
        R2 = table(M2, bad)
        assert [r[0] for r in R2] == [n(1)] and bad and said not in str(bad) + str(R2), (R2, bad)
        whole = gzip.compress(("\n".join(pack(real(n(k))) for k in range(200)) + "\n").encode())
        os.remove(os.path.join(d, "hearing_line.jsonl"))
        with open(os.path.join(d, "hearing_line.jsonl.gz"), "wb") as f: f.write(whole[:len(whole) // 2])
        M3, bad = read(d)
        assert any(k[2] == "the file ends here" for k in bad), bad
    print("test: all as it should be")
def main():
    if "--test" in sys.argv: return test()
    if len(sys.argv) < 2: sys.exit(__doc__)
    print("\t".join(HEAD))
    for d in sys.argv[1:]:
        M, bad = read(d.rstrip("/"))
        R = table(M, bad)
        for r in R: print("\t".join(r))
        print(f"{len(R)} lines, {sum(bad.values())} rows not read" + "".join(f"; {n} of {t} ({e}, {how})" for (t, e, how), n in sorted(bad.items())), file=sys.stderr)
if __name__ == "__main__": main()
