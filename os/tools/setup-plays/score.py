"""Join the browser and conversation observations by seed. No missing seed can pass."""
import argparse
import json
from collections import Counter
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("artifacts", type=Path)
parser.add_argument("phones", nargs="+", type=Path)
parser.add_argument("--out", type=Path)
parser.add_argument("--faces", type=Path, help="all 20 face segments rerun with the scene clock")
args = parser.parse_args()
seen = {}
stopped = []
for file in args.phones:
    for raw in file.read_text().splitlines():
        row = json.loads(raw)
        if row.get("aborted"):
            stopped.append(row)
            continue
        assert row["n"] not in seen, row["n"]
        seen[row["n"]] = row

recordings = [(file, False) for file in args.artifacts.rglob("cases.json")]
if args.faces:
    recordings += [(file, True) for file in args.faces.rglob("cases.json")]
for file, corrected_clock in recordings:
    data = json.loads(file.read_text())
    seed = int(data["seed"])
    assert 81 <= seed <= 120 and data["kind"] == "new-lamp"
    if args.faces and (seed > 100) != corrected_clock:
        continue
    log = file.with_name("check.log")
    if seed not in seen or not log.exists():
        continue
    row = seen[seed]
    assert "talk" not in row and row["kind"] == data["cases"][0]["setup_kind"]
    lines = log.read_text().splitlines()
    cases = [line for line in lines if line.startswith("CASE ")]
    row["talk"] = cases[0] if len(cases) == 1 else "missing verdict"
    row["other"] = [line for line in lines if line.startswith("FAIL ") and ":" in line and not line.startswith("FAIL case-")]
    if not row["talk"].startswith("CASE ok ") or not lines or not lines[-1].startswith(("PASS ", "FAIL ")):
        row["issues"].append("talk")
    if row["kind"] == "face":
        # A known name is never an input to the camera.
        case = data["cases"][0]
        probes = case.get("probes", [])
        row["visible"] = [p for p in probes if p.startswith("visible ")]
        row["identity"] = sorted(set(p for p in probes if p.startswith("match ")))
        row["match"] = sum(case["name"] in p for p in probes)
        row["after_return"] = sum(case["name"] in p for p in probes[len(probes)-probes[::-1].index("visible 1"):] if p.startswith("probe")) if "visible 1" in probes else 0

kinds = ("iPhone", "Android", "password", "power", "join", "face")
rows = []
for n in range(1, 121):
    row = seen.get(n, dict(n=n,kind=kinds[(n-1)//20],issues=["no phone result"]))
    assert row["kind"] == kinds[(n-1)//20]
    if n>80 and "talk" not in row:
        row["issues"].append("no conversation result")
    rows.append(row)
print("browser stops", Counter(str(r["issues"]) for r in stopped))
print("unrecovered", sorted({r["n"] for r in stopped}-set(seen)))
for k in kinds:
    group = [r for r in rows if r["kind"]==k]
    print(k, sum(not r["issues"] for r in group), "/", len(group), Counter(str(r["issues"]) for r in group))
print("right",sum(not r["issues"] for r in rows),"of 120")
print(Counter(r.get("talk") for r in rows if "talk" in r).most_common(6))
if args.out:
    args.out.write_text("".join(json.dumps(r, ensure_ascii=False)+"\n" for r in rows))
    if stopped:
        args.out.with_name("harness-stops.jsonl").write_text("".join(json.dumps(r)+"\n" for r in sorted(stopped,key=lambda x:x["n"])))
