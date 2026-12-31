#!/usr/bin/env python3
"""sure_unwritten.py [calls=RUN…] [people=BUSFOLDER…]     sure_unwritten.py --test
The lines whose name was surely heard (0.9 and more) while no last reading has "Lamp": just what `for_me.rs` keeps from the judge (`told_of`). As cases for a count: the same question as today, and once with the hearing told.
A row each: where it lies, `line`, `score`, `call` (the played call it lies in, or null: nobody's), `written_on_the_way` (an earlier reading had it), `taken` (settled as called today).
`calls=`: a play's folder; a sure hearing within a played call by name, from 0.3 s before it to 3.5 s behind its beginning. `people=`: a folder of topics, one a file, of an hour in which nothing was played.
A hearing belongs to the line open at the moment the name began; with two open, to both, a row each. Line numbers and counts, no word of anybody's. Rows go to stdout, sums to stderr."""
import sys, os, re, json, gzip, glob, base64
SURE = .9; NAME = re.compile(r"\blamp(ed|s)?\b", re.I); T = ("hearing/line", "call/verdict", "name/heard")
def rows(p):
    with (gzip.open if p.endswith(".gz") else open)(p, "rt") as f:
        for l in f:
            try: yield json.loads(l)
            except ValueError: pass
def one(d, n):
    return next((d + "/" + n + e for e in ("", ".gz") if os.path.exists(d + "/" + n + e)), None)
def folder(d):
    M = []
    for t in T:
        p = one(d, t.replace("/", "_") + ".jsonl")
        if not p: sys.exit(f"{d}: no {t} in it")
        M += [(m["header"]["at_unix_ms"], t, json.loads(base64.b64decode(m["payload_b64"]))) for m in rows(p) if "payload_b64" in m]
    return sorted(M, key=lambda m: m[0])
def cases(M, calls):
    L, H = {}, {}
    for at, t, b in M:
        if t == "name/heard":
            x = H.setdefault(b.get("hearing"), dict(at=at - (b.get("ago_ms") or 0), best=0, last=0)); x["last"] = b.get("score") or 0; x["best"] = max(x["best"], x["last"])
        else:
            x = L.setdefault(b["line"], dict(a=at, z=at, said="", last="", way=False, taken=False))
            if t == "hearing/line":
                if b.get("words"): x["last"] = b["words"]; x["way"] |= bool(NAME.search(b["words"]))
                other = (b.get("other_reading") or {}); x["way"] |= bool(NAME.search(str(other)))
                if not x.get("final"): x["z"] = at
                x["final"] = x.get("final") or b.get("final")
            elif b.get("settled"): x["taken"] = bool(b["called"].get("open"))
    for h in H.values():
        if h["last"] < SURE: continue
        call = next((i for i, a, z in calls if a - 300 <= h["at"] <= a + 3500), None)
        for l, x in L.items():
            if x["a"] - 1500 <= h["at"] <= x["z"] and x["last"] and not NAME.search(x["last"]): yield dict(line=l, score=round(h["last"], 3), call=call, written_on_the_way=x["way"], taken=x["taken"])
def test():
    E = lambda at, t, **b: (at, t, b); V = lambda at, l, o: E(at, "call/verdict", line=l, settled=True, called=dict(open=o))
    M = [E(0, "hearing/line", line="a", words=""), E(900, "name/heard", hearing=1, score=.97, ago_ms=400), E(3000, "hearing/line", line="a", words="Hey man, what", final=True), V(3100, "a", False),
         E(9000, "hearing/line", line="b", words=""), E(9900, "name/heard", hearing=2, score=.95), E(11000, "hearing/line", line="b", words="Hey Lamp", final=True), V(11100, "b", True),
         E(20000, "hearing/line", line="c", words="x"), E(20500, "name/heard", hearing=3, score=.95), E(20900, "name/heard", hearing=3, score=0), E(22000, "hearing/line", line="c", words="x y", final=True),
         E(30000, "hearing/line", line="d", words="the Lamp"), E(30500, "name/heard", hearing=4, score=.93), E(32000, "hearing/line", line="d", words="the land", final=True), V(32100, "d", False)]
    R = list(cases(M, [("over-01", 400, 2500)]))
    assert [(r["line"], r["call"], r["written_on_the_way"], r["taken"]) for r in R] == [("a", "over-01", False, False), ("d", None, True, False)], R
    print("test: all as it should be")
def main():
    if "--test" in sys.argv: return test()
    for arg in sys.argv[1:]:
        kind, d = arg.split("=", 1); C = []
        if kind == "calls":
            C = [(c["id"], s["from"], s["to"]) for c in rows(one(d, "cases.jsonl")) for s in c.get("said") or [] if s.get("from") and re.match(r"\W*((hey|hi|hello)\W+)?lamp\b", s["words"], re.I)]
            M = folder(d + "/lamp")
        else: M = folder(d)
        R = [dict(at=arg.split("/")[-2] if kind == "people" else os.path.basename(d.rstrip("/")), **r) for r in cases(M, C)]
        for r in R: print(json.dumps(r))
        print(f"{arg.split('/')[-2] if kind == 'people' else os.path.basename(d.rstrip('/'))}: {len(R)} lines, {sum(r['call'] is not None for r in R)} in a played call, taken today {sum(r['taken'] for r in R)}, the name in an earlier reading {sum(r['written_on_the_way'] for r in R)}", file=sys.stderr)
if __name__ == "__main__": main()
