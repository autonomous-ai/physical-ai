"""One receipt per planned seed, including a play without a recording or completed verdict."""
import json
from pathlib import Path
import sys

plan = json.loads(Path(__file__).with_name("plays.json").read_text())
first = plan["first_seed"]
total = plan["machines"] * plan["plays_each"]
seen = {}
for file in Path(sys.argv[1]).rglob("cases.json"):
    cases = json.loads(file.read_text())
    seed = int(cases["seed"])
    assert first <= seed < first + total and seed not in seen
    case, = cases["cases"]
    check = file.with_name("check.log")
    lines = check.read_text().splitlines() if check.exists() else []
    result = next((line.split()[1] for line in lines if line.startswith("CASE ")), "died")
    detail = next((json.loads(line.removeprefix("INFO own: ")) for line in lines if line.startswith("INFO own: ")), {})
    errors = [line[:230] for line in lines if line.startswith("FAIL ") and not line.startswith(("FAIL case-", "FAIL made-own-skill"))]
    if not detail or not lines or lines[-1] not in ("PASS made-own-skill", "FAIL made-own-skill"):
        result = "died"
        errors += lines[-4:]
    beside = file.with_name("beside.log")
    if beside.exists():
        detail["agent"] = [line for line in beside.read_text().splitlines() if "refused" in line or "sample-stale" in line or "not asked" in line]
    seen[seed] = result
    print("SKILL", json.dumps([seed, result, case, detail, errors], separators=(",", ":")))
for seed in range(first, first + total):
    if seed not in seen:
        print("SKILL", json.dumps([seed, "died", {}, {}, ["no cases.json"]]))
print("Skill receipts:", sum(r == "ok" for r in seen.values()), "of", total,
      "including", total - sum(r != "died" for r in seen.values()), "with no verdict")
