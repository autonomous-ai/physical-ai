import collections, json, sys
import alone_built as A
R = [r for f in sys.argv[1:] for r in json.load(open(f))]
C = collections.defaultdict(collections.Counter)
for r in R:
    k = (r["scene"], r["told"]); c = C[k]; st = r["steps"]; c["moments"] += 1; c["steps"] += len(st)
    heard = [A.field(s["raw"], "listening").strip().lower() not in ("nothing", "nothing new", "") for s in st]
    c["still heard in steps 2-4"] += sum(heard[1:]); t = [i for i, s in enumerate(st) for a, w in s["acts"] if a == "talk"]
    c["spoke"] += bool(t); c["spoke twice"] += len(t) > 1; c["acts in step 1"] += bool(st and st[0]["acts"]); c["acts in steps 2-4"] += sum(bool(s["acts"]) for s in st[1:])
    c["note kept"] += sum(a == "note" for s in st for a, w in s["acts"])
for k, c in sorted(C.items()): print(k, dict(c))
print("OWN MOTORS, and every step that speaks:")
for r in R:
    for i, s in enumerate(r["steps"]):
        t = [w for a, w in s["acts"] if a == "talk"]
        if t or r["sound"].endswith("_own"): print(r["sound"], r["scene"], r["told"], i + 1, "|", A.field(s["raw"], "thought")[:90], "|", A.field(s["raw"], "my notes")[:90], "| TALK" if t else "", *t)
