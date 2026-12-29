"""What did the lamp want to say of its own accord, by *things* and not by wishes? Two wishes are one thing if they share half of the rarer one's content words, each held against the thing's all. Numbers; -v prints the lamp's wishes, for this Mac alone.
things.py DAY.bus.jsonl[.gz] [-v] [FROM TO]"""
import json, sys, gzip, collections, datetime, re
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime("%H:%M:%S"); STOP = set("the a an is are it its be been to of on in at and or for with this that these those there here they them their you your i me my we us our he she his her do does did if so again now still back today right might maybe may could would can one some all just not no very what who how when about ask tell say mention them someone somebody person people want look looks like".split())
W = lambda s: {re.sub(r"(ing|es|s|ed)$", "", w) for w in re.findall(r"[a-z']+", (s or "").lower()) if w not in STOP and len(w) > 2}
p = sys.argv[1]; A = {}; D = collections.defaultdict(list); first = last = None
sys.path.insert(0, __import__("os").path.dirname(__import__("os").path.abspath(__file__)) + "/../name_and_short_words")
from lines import messages
for at, t, b in messages(p, ("thought/step", "mind/decision")):
    first = first or at; last = at
    if t == "thought/step":
        for i, a in enumerate(b.get("actions") or []):
            if a.get("kind") == "talk": A[f"{b['id']}-{i}"] = (at, a.get("what") or "")
    elif b.get("cause") == "moment" and b.get("cause_id"): D[re.sub(r"-again-\d+$", "", b["cause_id"])].append("said" if b.get("said") else b.get("quiet"))
G = []
for k, (at, w) in A.items():
    s = W(w); best = max(G, key=lambda g: len(s & g["w"]) / max(1, len(s)), default=None)
    if best and s and len(s & best["w"]) / len(s) >= .5: best["n"].append((at, k, w)); best["w"] |= s if len(best["w"]) < 12 else set()
    else: G.append(dict(w=set(s), n=[(at, k, w)]))
h = (last - first) / 3.6e6; print(T(first), T(last), f"{h:.1f} h | wishes {len(A)} | things {len(G)} | the biggest", sorted((len(g["n"]) for g in G), reverse=True)[:8]); H = [any("said" in D.get(k, []) for _, k, _ in g["n"]) for g in G]; print("things heard at least once", sum(H), "| wishes said", sum("said" in v for v in D.values()))
print("wished once", sum(len(g["n"]) == 1 for g in G), "| never heard things, last word on them", collections.Counter((D.get(g["n"][-1][1]) or ["no decision"])[-1] for g, x in zip(G, H) if not x))
if "-v" in sys.argv:
    for g, x in sorted(zip(G, H), key=lambda y: -len(y[0]["n"])): print(len(g["n"]), "heard" if x else "-", T(g["n"][0][0]), T(g["n"][-1][0]), "|", g["n"][0][2][:90], "|", collections.Counter(q for _, k, _ in g["n"] for q in D.get(k, [])))
