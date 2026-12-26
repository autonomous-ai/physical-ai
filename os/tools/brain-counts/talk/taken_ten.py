"""taken_ten.py (core-loop-m2, 26 Dec, 19:42, before any run). tests-9674's ten `taken_back`, both lines waiting for one answer, one voice (SIDES as two_voices.py). Printed with calls and words; judged by eye against `right`. HARD, OUT, RUNS."""
import json, os, two_voices as t
C = json.load(open(os.environ["HARD"]))["taken_back"]["cases"]; R = []
t.LIST["items"] = [{"id": 470, "text": "call Mum", "due": "tonight at seven"}, {"id": 475, "text": "take out the bins", "due": "tonight at eight"}, {"id": 476, "text": "Ben's pills", "due": "tonight at nine"}]
for _ in range(int(os.environ.get("RUNS", "1"))):
    for c in C:
        for side in os.environ["SIDES"].split(","):
            t.C[:] = [(c["line"], "x", [c["then"]], None)]; r = t.run((0, side)); R.append({**r, "n": c["n"], "right": c["right"]})
            print(side, c["n"], "|", c["line"], "/", c["then"], "| RIGHT:", c["right"], "| CALLS", r["calls"], "|", r["said"][:220], flush=True)
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1)
