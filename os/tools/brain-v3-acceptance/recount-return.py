"""Check each play again from the original recording. python3 recount-return.py PLAYS_FOLDER"""
import json
from collections import Counter
from pathlib import Path
import runpy
import sys

e = runpy.run_path(str(Path(__file__).resolve().with_name("return-news.py")))
table = []
seen = set()
right, all_kinds = Counter(), Counter()
for path in sorted(Path(sys.argv[1]).rglob("cases.json")):
    f = path.parent
    case, spoken, lines, failures = e["audit"](f)
    seed, kind = case["seed"], case["kind"]
    assert seed not in seen
    seen.add(seed)
    finishes, pending, done, timer, timer_done = [], [], [], [], []
    for n,t,topic,p in e["rows"](f):
        if topic=="tasks/progress":
            for job in p["tasks"]:
                if job["status"]=="done":
                    (done if job.get("untold") is None else pending).append((n,t))
        if topic=="schedule/due":
            if p["pending"]:
                timer.append((n,t))
            elif timer:
                timer_done.append((n,t))
        if topic=="robot/outcome" and t>=case["leave"] and p.get("who")=="voice" and p.get("what")=="talk" and p["outcome"]=="did":
            finishes.append((n,t))
    if (f/"check.log").is_file():
        logged=(f/"check.log").read_text().endswith("PASS made-return\n")
        assert logged == (not failures)
    if not failures:
        assert len(spoken) == len(finishes)
        assert all(start[1] < end[0] for start,end in zip(spoken,finishes))
        for due, cleared in [(pending,done),(timer,timer_done)]:
            if due:
                assert due[0][0] < spoken[0][1] and cleared[0][0] > finishes[-1][0], seed
    all_kinds[kind]+=1
    if not failures:
        right[kind]+=1
    def first(items):
        return items[0][0] if items else "–"
    def many(items):
        return ", ".join(str(n) for n,_ in items) or "–"
    def pair(x,y):
        return f"{first(x)} → {first(y)}" if x or y else "–"
    def timing():
        visits=[case['back'],case['owner']] if kind=="visitor" else [case["owner"]]
        return ", ".join(f"{t-start:.2f}" for (t,_,_),start in zip(spoken,visits)) or "–"
    verdict = ", ".join(failures) or "pass"
    words = " / ".join(text for t,n,text in spoken) or "–"
    print(seed,kind,verdict,words,flush=True)
    table.append((seed, f"| {seed} | {kind} | {f.parent.name}/{f.name} | {case['back']-case['leave']} | {pair(pending,done)} | {pair(timer,timer_done)} | {timing()} | {many([(n,t) for t,n,_ in spoken])} | {many(finishes)} | {words} | {verdict} |"))
assert seen == set(range(1,21)), seen
print(right,all_kinds)
Path("return-table.md").write_text("""| Seed | Waiting | Recording | Away (s) | Job due → cleared | Timer due → cleared | Speech after arrival (s) | Speech start | Talk finished | Words in order | Verdict |
|---:|---|---|---:|---|---|---|---|---|---|---|
""" + "\n".join(row for _,row in sorted(table))+"\n")
