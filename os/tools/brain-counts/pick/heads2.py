import sys, os, json, random, concurrent.futures as cf; sys.path.insert(0, os.getcwd())
import built_work as B
B.HEADS = {k: B.HEADS[k] for k in ("built", "in hand")} | {"agent": "What you are working on, your agent doing it while you talk, and what you have worked on since you started, each with its number:", "work": "Your work: what you are working on and what you have done since you started, each with its number:"}
GO = r"train|hanoi|sign-?up|website"; HOW = r"still|under way|going|not (yet|done)|on it|hanoi"
L = [("What are you working on?", GO), ("What are you busy with?", GO), ("How's it going with the trains?", HOW), ("Any news on those trains?", HOW)]
J = [(h, (s, l, w, "about", k)) for k in range(int(os.environ.get("RUNS", "6"))) for l, w in L for s in ("three", "full") for h in B.HEADS]; random.shuffle(J)
with cf.ThreadPoolExecutor(8) as x: R = [r for r in x.map(lambda j: B.one(j[1], j[0]), J) if r]
json.dump(R, open(os.environ["OUT"], "w"))
for h in B.HEADS: print(h, {l: f"{sum(r['ok'] and not any(c[0] in ('web_search', 'start_agent_task', 'look_for') for c in r['calls']) for r in R if r['head'] == h and r['line'] == l)}/{sum(r['head'] == h and r['line'] == l for r in R)}" for l, _ in L}, "searched", sum(any(c[0] == "web_search" for c in r["calls"]) for r in R if r["head"] == h))
