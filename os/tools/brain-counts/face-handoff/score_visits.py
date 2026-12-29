"""Compare the actual history strings without interpreting the lamp's wording."""
import itertools
import json
import sys

phases = (0, 1, 3, 5, 7)
scenes = ("poor", "clear", "pair")
expected = set(itertools.product(phases, scenes))
rows = {}
for line in sys.stdin:
    trial = json.loads(line)
    key = trial["phase"], trial["scene"]
    if key not in expected:
        raise ValueError(f"unexpected or duplicate trial {key}")
    expected.remove(key)
    rows[key] = trial
if expected:
    raise ValueError(f"missing trials {sorted(expected)}")

ok = True
for scene in scenes:
    group = [rows[p, scene] for p in phases]
    whole = sum(r["spoken"] and r["same_visit"] and r["drink"] for r in group)
    print(scene, "spoken visit and drink", whole, "of 5, greeting window (ms)",
          [r["hello_ms"] for r in group])
    ok &= whole == 5
    if scene == "clear":
        ok &= all(not r["split"] and not r["hello_ms"] for r in group)
    if scene == "poor":
        ok &= all(r["split"] for r in group)


def same(scene, control, when):
    return sum(rows[p, scene][when] == rows[p, control][when] for p in phases)


for when in ("now", "later"):
    clear = same("poor", "clear", when)
    pair = same("poor", "pair", when)
    distinct = 5 - same("clear", "pair", when)
    print(when, "matches clear", clear, "matches pair", pair,
          "distinct controls", distinct, "of 5")
    ok &= clear == distinct == 5 and pair == 0
if not ok:
    raise SystemExit("recovery or visitor control failed")
