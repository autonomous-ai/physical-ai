"""The row name/heard: is any message lost, and does whoever needs it read it? name_msgs.py RECORDFOLDER...
Lost: a gap in `seq` of one start of `pai-name`, in what the recorder got. Read by the ear: `call/verdict` tells the score it went by; it has to be the best one of a hearing in that line. Read by the gate: asleep, each hearing from 0.9 on opens the senses."""
import sys, os, json, gzip, base64, collections, glob
def rows(p):
    for l in (gzip.open(p, "rt", errors="ignore") if p.endswith("gz") else open(p, errors="ignore")):
        try: r = json.loads(l); yield r["header"], json.loads(base64.b64decode(r["payload_b64"]))
        except (ValueError, KeyError, EOFError): pass
def f(d, n):
    for p in (f"{d}/{n}.jsonl", f"{d}/{n}.jsonl.gz"):
        if os.path.exists(p): return list(rows(p))
    return []
T = collections.Counter(); Bad = []
for d in sys.argv[1:]:
    try: N = f(d, "name_heard")
    except (OSError, EOFError): continue
    if not N: continue
    B = collections.defaultdict(list)
    for h, b in N: B[h["boot"]].append(h["seq"])
    got = sum(len(set(s)) for s in B.values()); span = sum(max(s) - min(s) + 1 for s in B.values()); X = {}
    for h, b in N: X.setdefault((h["boot"], b["hearing"]), []).append((h["at_us"], b["score"]))
    T["messages"] += len(N); T["starts"] += len(B); T["seq span"] += span; T["seq got"] += got; T["hearings"] += len(X)
    V = f(d, "call_verdict"); L = {}
    for h, b in f(d, "hearing_line"): L.setdefault(b["line"], [b.get("start_us"), 0]); L[b["line"]][1] = h["at_us"]
    G = [(h["at_us"], b["open"]) for h, b in f(d, "gate_senses")]
    def awake(us):
        o = True
        for at, op in G:
            if at <= us: o = op
        return o
    for (bt, hr), v in X.items():
        c = [t for t, s in v if s >= .9]
        if c and G and G[0][0] < hr and not awake(hr): T["asleep, sure"] += 1; T["asleep, sure, the gate opened within 0.3 s"] += any(op and 0 <= at - c[0] < 300_000 for at, op in G)
    S = {}
    for h, b in V:
        if b.get("settled"): S[b["line"]] = b
    for k, b in S.items():
        if k not in L or not L[k][0]: continue
        a, e = L[k][0] - 1_500_000, max(b.get("ended_us") or 0, L[k][0]); M = [[s for _, s in v] for (bt, hr), v in X.items() if a <= hr <= e and awake(hr)]
        T["lines"] += 1
        if M and max(map(max, M)) >= .5:
            T["lines with a hearing from 0.5"] += 1; ok = b.get("score") is not None and any(abs(b["score"] - x) < .001 for m in M for x in m); T["the ear has its score"] += ok
            if max(map(max, M)) >= .9: T["sure ones"] += 1; T["sure, the ear has it"] += ok
            if not ok: Bad.append((os.path.basename(os.path.dirname(d)) if d.endswith("lamp") else os.path.basename(d), k[-8:], round(max(map(max, M)), 2), b.get("score")))
    print(d.replace(os.path.expanduser("~"), "~")[-60:], "messages", len(N), "of", span, "starts", len(B), flush=True)
print(dict(T)); print(len(Bad), Bad[:25])
