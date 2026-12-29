"""The piece up to the lamp's name, from 1.5 s before the first sign (today) or from where its "Hey" begins: 0.7 s, which holds the "Hey" of 95 in 100 (hey_begins.py), and 0.5 s, the contract's SAID_BEFORE_US, beside it. It ends 0.15 s behind where the sound was surest, as in the program.
Fresh calls alone: played "Hey Lamp" lines with a sound from 0.5 to 0.9 that no count of mine has read. Our own reader. from_the_hey.py cut | read | others | tv
Bars, set on 29 December before any of it was read (#13080, 8172053466): at least 1 in 5 of the calls back whose name is neither in the line nor in today's piece; none lost on balance; of others' names and the television not one more."""
import sys, os, json, re, glob, base64, bisect, collections, random, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../after", H + "/../stream"]; import half_heard as hh; from is_call import name; D = H + "/hey"; FROM = {"today": 1.5, "hey": .7, "said": .5}
def names(d):
    N = {}
    for l in hh.op(d + "/name_heard.jsonl"):
        try:
            r = json.loads(l); b = json.loads(base64.b64decode(r["payload_b64"])); h = r["header"]; n = N.setdefault(b["hearing"], [0, h["at_unix_ms"] - h["at_us"] / 1000, 0])
            if b["score"] > n[0]: n[0], n[2] = b["score"], h["at_us"] - b.get("ago_ms", 0) * 1000
        except Exception: pass
    return d, N
if __name__ == "__main__":
    os.makedirs(D + "/half", exist_ok=True); os.path.islink(D + "/stops") or os.symlink("half", D + "/stops")
    if sys.argv[1] == "cut":
        old = {m["hearing"] for m in json.load(open(H + "/half/plan.json"))}; P = hh.played(); S = [p[0] for p in P]
        Q = sorted({os.path.dirname(p) for p in glob.glob(hh.L + "*/*/name_heard.jsonl*") + glob.glob(hh.L + "*/name_heard.jsonl*") if hh.there(os.path.dirname(p) + "/mic2_audio.jsonl")}); Q = [d for d in Q if "owner" not in d]; W = []
        with cf.ProcessPoolExecutor(5) as e:
            for d, N in e.map(names, Q):
                best = {}
                for k, (s, o, top) in N.items():
                    t = k / 1000 + o; i = bisect.bisect_right(S, t + 300) - 1
                    if i < 0 or t > P[i][0] + 2600 or s < .5: continue
                    if P[i] not in best or s > best[P[i]][1]: best[P[i]] = (k, s, o, top)
                W += [dict(session=d, hearing=k, score=round(s, 3), top=top, voice=p[3], words=p[2], a=max(k - 1_500_000, (p[0] - 1000 - o) * 1000), b=(p[1] + 500 - o) * 1000) for p, (k, s, o, top) in best.items() if s < .9 and k not in old]
        seen = set(); W = [w for w in W if not (w["hearing"] in seen or seen.add(w["hearing"]))]; random.Random(30).shuffle(W); print("fresh, half heard", len(W)); B = collections.defaultdict(list); [B[w["session"]].append(w) for w in W[:260]]; hh.H = D
        with cf.ProcessPoolExecutor(5) as e: M = [x for o in e.map(hh.cut, B.items()) for x in o]
        json.dump(M, open(D + "/plan.json", "w")); print(len(M), "cut", collections.Counter(m["voice"] for m in M))
    if sys.argv[1] == "read":
        import stop_read as q
        q.H = D; J = []
        for m in json.load(open(D + "/plan.json")):
            y = open(f"{D}/half/{m['file']}", "rb").read(); at = lambda us: max(0, int((us - m["a"]) * .016)) * 2; end = at(m["top"] + 150_000); J.append((dict(m, how="line"), "parakeet"))
            for how, s in FROM.items(): f = f"{how}-{m['file']}"; open(f"{D}/half/{f}", "wb").write(y[at(m["hearing"] - s * 1e6):end] + bytes(9600)); J.append((dict(m, how=how, file=f), "parakeet"))
        random.Random(3).shuffle(J)
        with cf.ThreadPoolExecutor(2) as e: Z = list(e.map(q.read, J))
        json.dump(Z, open(D + "/read.json", "w"))
    if sys.argv[1] in ("read", "sum"):
        Z = json.load(open(D + "/read.json")); G = collections.defaultdict(dict); [G[z["hearing"]].__setitem__(z["how"], bool(name(z.get("got")))) for z in Z if "error" not in z]; X = [g for g in G.values() if len(g) == 4]; print(len(Z), "readings, errors", sum("error" in z for z in Z), "| calls", len(X)); print({k: sum(g[k] for g in X) for k in ("line", *FROM)})
        for k in FROM: print(k, "| line or piece", sum(g["line"] or g[k] for g in X))
        M = [g for g in X if not g["line"] and not g["today"]]; T = [g for g in X if not g["line"] and g["today"]]; print("neither line nor today's piece", len(M), "| back by 0.7", sum(g["hey"] for g in M), "by 0.5", sum(g["said"] for g in M), "| only today's piece had it", len(T), "| of those lost by 0.7", sum(not g["hey"] for g in T), "by 0.5", sum(not g["said"] for g in T))
