"""Calls whose sound was 0.5 to 0.9 and whose name our own reader wrote neither in the line nor in the piece: does a tighter or wider cut around the name's first sign have it? With the television's sounds beside it."""
import json, sys, os, random, collections, concurrent.futures as cf
H = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [H, H + "/../after", H + "/../stream"]; import stop_read as q; from is_call import name; q.H = H + "/cuts21"; os.makedirs(q.H + "/stops", exist_ok=True)
R = [json.loads(l) for l in open(H + "/half/read.jsonl")]; W = {}
for f in ("where_words_low.json", "where_words.json"):
    for z in json.load(open(H + "/" + f)):
        if z.get("kind") == "call": W.setdefault(z["hearing"], []).append(z.get("got"))
K = [(r, "miss" if not name(r["got"]) and not any(name(x) for x in W.get(r["hearing"], [])) else "had", H + "/half/" + r["file"]) for r in R if r["score"] < .9]; had = [k for k in K if k[1] == "had"]; random.Random(5).shuffle(had); K = [k for k in K if k[1] == "miss"] + had[:20]
K += [(t, "tv", H + "/tv/half/" + t["file"]) for f in ("tv60c-read.jsonl", "tv30b-read.jsonl") for t in map(json.loads, open(H + "/" + f)) if t["how"] == "room" and .6 <= t["score"]][:60]
CUT = [(1.5, .15), (1.0, .15), (.6, .15), (.3, .15), (.6, .4), (.3, .4), (.3, .8)]; J = []
for r, kind, p in K:
    y = open(p, "rb").read()
    for b, a in CUT:
        # a hearing's first sign is about where "Lamp" begins to be sure, 1.5 s into the piece
        s = y[int((1.5 - b) * 16000) * 2:int((1.5 + a) * 16000) * 2 + 0]; f = f"{kind}-{r['hearing']}-{b}-{a}.pcm"; open(q.H + "/stops/" + f, "wb").write(s + bytes(9600)); J.append((dict(kind=kind, hearing=r["hearing"], cut=f"{b}/{a}", file=f), "parakeet"))
random.Random(2).shuffle(J)
with cf.ThreadPoolExecutor(2) as e: Z = list(e.map(q.read, J))
json.dump(Z, open(H + "/cuts21.json", "w")); print(len(Z), "errors", sum("error" in z for z in Z)); G = collections.defaultdict(dict)
for z in Z: G[z["kind"], z["hearing"]][z["cut"]] = bool(name(z.get("got")))
for kind in ("miss", "had", "tv"):
    X = [g for k, g in G.items() if k[0] == kind]; print(kind, len(X), {f"{b}/{a}": sum(g.get(f"{b}/{a}", False) for g in X) for b, a in CUT}, "any", sum(any(g.values()) for g in X))
