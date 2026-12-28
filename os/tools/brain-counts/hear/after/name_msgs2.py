import sys, os, glob, collections; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); from name_msgs import f
T = collections.Counter(); boots, src, ear = set(), collections.Counter(), set(); miss = []; tot = 0
for d in sorted(glob.glob(os.path.expanduser("~/lamp-camera/t1228-*/lamp")) + glob.glob(os.path.expanduser("~/lamp-sessions/mon-1228/*/"))):
    N = f(d, "name_heard")
    if not N: continue
    V = f(d, "call_verdict"); sc = [(h["at_us"], b["score"]) for h, b in V if b.get("score") is not None]; Ls = {}; G = [(h["at_us"], b["open"]) for h, b in f(d, "gate_senses")]
    for h, b in f(d, "hearing_line"): x = Ls.setdefault(b["line"], [b.get("start_us") or h["at_us"], 0]); x[1] = h["at_us"]
    end = max(h["at_us"] for h, _ in N); beg = min(h["at_us"] for h, _ in N); tot += (max([h["at_us"] for h, _ in f(d, "hearing_line")] + [end]) - min([h["at_us"] for h, _ in f(d, "hearing_line")] + [beg])) / 3.6e9
    X = {}
    for h, b in N: boots.add(h["boot"]); src[h["source"]] += 1; X.setdefault(b["hearing"], []).append(b["score"])
    for h, b in V: ear.add(h["boot"])
    def awake(us):
        o = True
        for at, op in G:
            if at <= us: o = op
        return o
    for hr, s in X.items():
        if max(s) < .9 or not awake(hr): continue
        inn = [k for k, (a, e) in Ls.items() if a - 500_000 <= hr <= e]
        if not inn: T["sure, no line there"] += 1; continue
        T["sure, in a line"] += 1; ok = any(abs(x - y) < .001 for x in s for t, y in sc if abs(t - hr) < 60e6); T["and a verdict went by it"] += ok
        if not ok: miss.append((d.split("/")[-2][-14:], round(max(s), 2), [round((hr - Ls[k][0]) / 1e6, 1) for k in inn], [round((Ls[k][1] - hr) / 1e6, 1) for k in inn]))
print(dict(T), "hours", round(tot, 1), "starts of pai-name", len(boots), "of pai-hear", len(ear), "source", dict(src)); print(miss)
