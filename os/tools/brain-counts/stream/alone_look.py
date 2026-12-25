"""alone_look.py FILE...: runs of alone_built.py (whole files or a stopped run's own), each in one line, then its acts and thoughts in order"""
import json, re, sys, collections
f = lambda t, k: (re.search(rf"^{k}:[ \t]*(.*)$", t, re.M) or [0, ""])[1]
SHOW = "-v" in sys.argv
for fn in [a for a in sys.argv[1:] if a != "-v"]:
    R = json.load(open(fn)); R = R if isinstance(R, list) else [R]
    for r in R:
        S = r["steps"]; n = len(S); A = [" + ".join(" ".join(a).strip() for a in s["acts"]) for s in S]; th = [f(s["raw"], "thought") for s in S]
        run = best = 0
        for i in range(n): run = run + 1 if A[i] and i and A[i] == A[i - 1] else (1 if A[i] else 0); best = max(best, run)
        same = sum(th[i] == th[i - 1] for i in range(1, n)); talk = sum(any(a[0] == "talk" for a in s["acts"]) for s in S)
        print(f"{fn.split('/')[-1][:8]} {r['scene']:5} {r['side']:4} steps {n} · acting {sum(map(bool, A))} · kinds {len(set(filter(None, A)))} · same in a row {best} · talk {talk} · thoughts {len(set(th))}, the last one again {same} · the old sound's thought {sum('what was that sound' in t.lower() for i, t in enumerate(th) if i != 10)} · {collections.Counter(filter(None, A)).most_common(5)}")
        if SHOW: [print("   ", i, A[i] or "-", "|", th[i][:110]) for i in range(n) if not i or (A[i], th[i]) != (A[i - 1], th[i - 1])]
