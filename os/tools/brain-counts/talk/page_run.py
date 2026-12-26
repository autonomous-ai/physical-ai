"""page_run.py (core-loop-m2, 26 Dec, 10:13). Customize's page-count.py (customize/count-pages d05db1f14): its eight requests, its judge, through count.ask: one call at a time, the key from the environment, thinking off as the lamp has it. What was called with which arguments, and what was said, is written down.
PLAYS (the unpacked plays-0), RUNS (5), OUT."""
import json, os, sys
from pathlib import Path
here = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [here, here + "/account-count-45274091ae"]; import count, page_count as P
rows = list(P.cases(Path(os.environ["PLAYS"])))
if os.environ.get("DRY"):
    for n, e, b in rows: print(n, e, {k: v for k, v in b.items() if k not in ("messages", "tools")}, len(b["tools"]), len(b["messages"]), "|", b["messages"][-1]["content"][:200])
    b = rows[0][2]; print(b["messages"][0]["content"][-1500:]); print([t["function"]["name"] for t in b["tools"]]); print(json.dumps([t for t in b["tools"] if "skill" in t["function"]["name"]], indent=1)); sys.exit()
R = []
for r in range(int(os.environ.get("RUNS", "5"))):
    for n, e, b in rows:
        a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "stream": True, "thinking": {"type": "disabled"}})
        R.append(dict(case=n, want=e, line=b["messages"][-1]["content"], failed=None if a else why, said=" ".join(a[0].split()) if a else "", calls=a[1] if a else []))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
print("failed", [x["failed"] for x in R if x["failed"]])
for n, e, _ in rows:
    q = [x for x in R if x["case"] == n and not x["failed"]]; print(f"ROW | {n} | {e} alone {sum([c[0] for c in x['calls']] == [e] for x in q)} | of {len(q)}")
    for x in q: print("    ", x["calls"], "|", x["said"][:160])
