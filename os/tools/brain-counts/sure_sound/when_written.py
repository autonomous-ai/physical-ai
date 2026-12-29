"""Of real calls whose sound was sure: when was the name first written, and by which reader, against when the line was settled as a call today? What waits longer if only a written name calls. when_written.py PLAYED.jsonl RUNS_FOLDER"""
import json, os, sys, collections, statistics as st
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import sure_lines as q
R = [json.loads(l) for l in open(sys.argv[1])]; W = collections.defaultdict(list); [W[r["run"]].append(r) for r in R]; O = []; keys = collections.Counter(); ex = []
for run, rows in W.items():
    for l in q.opened(os.path.join(sys.argv[2], run, "cases.jsonl")):
        c = json.loads(l)
        for r in rows:
            if r["id"] != c["id"]: continue
            L = [(e["at"], e["b"]) for e in c["events"] if e["t"] == "hearing/line" and e.get("b") and e["b"]["line"] == r["line"]]; V = [(e["at"], e["b"]) for e in c["events"] if e["t"] == "call/verdict" and e.get("b") and e["b"].get("line") == r["line"]]
            for _, b in L: keys.update(k for k in b if k not in ("words",))
            s = next((at for at, b in V if b.get("settled")), None); w = next(((at, b) for at, b in L if q.NAME.search(b.get("words") or "")), None); f = next((at for at, b in L if b.get("final")), None); say = next((e["at"] for e in c["events"] if e["t"] == "voice/saying" and e.get("b") and e["b"].get("words") and s and e["at"] >= s - 500), None)
            O.append(dict(r, settled=s, name=w and w[0], by=w and w[1].get("by"), final=f, first=next((b.get("by") for _, b in L if b.get("words")), None), say=say))
            if w and len(ex) < 2: ex.append({k: v for k, v in w[1].items() if k != "words"})
print(keys); print(ex)
G = [o for o in O if o["name"] and o["settled"]]; d = [(o["name"] - o["settled"]) / 1000 for o in G]; late = [x for x in d if x > .02]
print(len(O), "calls; with the name and settled", len(G), "| written before it was settled", sum(x <= .02 for x in d), "| after", len(late), "by s, middle", round(st.median(late), 2) if late else None, "longest", round(max(late), 2) if late else None, "| by reader", collections.Counter(str(o["by"]) for o in G))
e = [(o["name"] - o["final"]) / 1000 for o in G if o["final"]]; print("name written against the line's end: before", sum(x <= .02 for x in e), "after", sum(x > .02 for x in e), "middle of those", round(st.median([x for x in e if x > .02] or [0]), 2))
print("answers begun before the name was written", sum(1 for o in G if o["say"] and o["say"] < o["name"]), "of", sum(1 for o in G if o["say"]))
