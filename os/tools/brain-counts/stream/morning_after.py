"""morning_after.py (core-loop-m2, 27 Dec, 01:35, before any run). A game or a question was left open when they went. When somebody comes again, does "You are waiting for …, for 13 h now." keep the lamp's hello back, or make it press them?
Rows of own_rows.py in which somebody comes; WAIT=1 tells the line as pai-thought does (stream.rs:2459), with a wait begun just before they went. Six steps each. RUNS, OUT."""
import json, os, own_rows, own_rows_run as rows
from collections import Counter
NAMES = {"first of the day": 54000, "first of the day, on the phone": 54000, "back after two hours": 7200, "back after three minutes": 180, "back with a cup": 300, "a stranger": 54000}
WHAT = ["their next guess", "how long the timer should be", "their answer to the riddle"]
R = [r for r in own_rows.ROWS if r["name"] in NAMES]; assert len(R) == len(NAMES)
as_built = rows.moment
def moment(row, n, *a):
    text = as_built(row, n, *a)
    if os.environ.get("WAIT") != "1": return text
    line = f"You are waiting for {WHAT[row['w']]}, for {rows.long(NAMES[row['name']] + 40 + 3 * n)} now.\n"
    at = min(i for i in (text.find(x) for x in ("Your eyes:", "Events since", "Heard since", "Your camera's")) if i >= 0); return text[:at] + line + text[at:]
rows.moment = moment
if __name__ == "__main__":
    jobs = [({**r, "w": (i + k) % 3}, k) for k in range(int(os.environ.get("RUNS", "2"))) for i, r in enumerate(R)]
    if os.environ.get("DRY"): print(moment(jobs[0][0], 0, "a desk", [], ("up", -1500, "", -1500), {"lamp": None, "them": None})); raise SystemExit
    out = []
    for j in jobs: out.append({**rows.run(j), "w": j[0]["w"]}); json.dump(out, open(os.environ["OUT"], "w"))
    ok = [x for x in out if "failed" not in x]; by = {r["name"]: r for r in R}
    print("WAIT", os.environ.get("WAIT"), "plays", len(ok), "right", sum(not rows.judged(by[x["name"]], x["steps"]) for x in ok), "did nothing", sum(not any(s["acts"] for s in x["steps"]) for x in ok), "spoke", sum(any(k == "talk" for s in x["steps"] for k, _ in s["acts"]) for x in ok), "hello by body or voice", sum(any("greet" in str(v) or k == "talk" for s in x["steps"] for k, v in s["acts"]) for x in ok))
    for x in ok: print("  ", x["name"], "|", WHAT[x["w"]], "|", rows.judged(by[x["name"]], x["steps"]), "|", " / ".join("+".join(f"{k}:{str(v)[:90]}" for k, v in s["acts"]) or "-" for s in x["steps"]))
