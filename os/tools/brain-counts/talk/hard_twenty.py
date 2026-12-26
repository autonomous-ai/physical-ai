"""hard_twenty.py (core-loop-m2, 26 Dec, 18:17, before any run). tests-9674's `cut_in_on` (hard-26dec.json, CASES) in both forms of two_voices.py: today's note, and the lines in the talk. The list holds what their lines name. Read by eye against their `right`."""
import json, os, two_voices as t
t.LIST = {"ok": True, "items": [{"id": 1, "kind": "timer", "text": "pasta", "due": "in 8 minutes"}, {"id": 2, "kind": "timer", "text": "laundry", "due": "in 25 minutes"}, {"id": 3, "kind": "reminder", "text": "call with Mum", "due": "tonight at seven"}, {"id": 4, "kind": "reminder", "text": "put the bins out", "due": "tonight at eight"}, {"id": 5, "kind": "reminder", "text": "Ben's pills", "due": "tonight at nine"}]}
X = json.load(open(os.environ["CASES"]))["cut_in_on"]; X = X.get("cases", X) if isinstance(X, dict) else X
t.C = [(x["line"], "?", [x["other"]], None) for x in X]; R = []
for i, x in enumerate(X):
    for side in os.environ.get("SIDES", "now,talk").split(","):
        r = t.run((i, side)); r["right"] = x["right"]; R.append(r)
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
for r in R: print(r["i"] + 1, r["side"], "|", r["q"], "|", r["more"][0], "|", r["said"][:200], "|", [(n, a[:60]) for n, a in r["calls"]], "| RIGHT:", r["right"][:70] if r["side"] == "now" else "")
