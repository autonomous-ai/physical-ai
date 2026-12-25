"""Compact evidence for every planned lamp play, including those without a recording or final check."""
from pathlib import Path
import json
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
    evidence = [line for line in lines if line.startswith(("CASE ", "INFO ring:", "FAIL "))]
    result = next((line.split()[1] for line in lines if line.startswith("CASE ")), "died")
    if not lines or lines[-1] not in ("PASS made-light", "FAIL made-light"):
        result = "died"
    if result == "died":
        evidence += lines[-4:]
    seen[seed] = result
    print("RING", json.dumps([seed, result, case, evidence], separators=(",", ":")))
for seed in range(first, first + total):
    if seed not in seen:
        print("RING", json.dumps([seed, "died", {}, ["no cases.json"]]))
print("Light receipts:", sum(r == "ok" for r in seen.values()), "of", total,
      "including", total - sum(r != "died" for r in seen.values()), "with no verdict")
