#!/usr/bin/env python3
"""Stands in for `pai-voice probe-tools ... --nightly` with no model: the first statements of the day become facts, word for word."""
import json, sys
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from night_pages import ask
w = sys.argv; door, person, day = (w[w.index(o) + 1] for o in ("--socket", "--person", "--day"))
got = ask(door, {"op": "nightly_prepare", "person": person, "day": day})
said = [r for r in got["input"]["records"] if r["heard"].startswith(("I ", "My ", "We "))][:5]
facts = [{"kind": "note", "claim": r["heard"], "cites": [r["id"]], "strength": "said"} for r in said]
done = ask(door, {"op": "nightly_apply", "person": person, "job": got["input"]["job"], "proposal": {"facts": facts}})
print(f"day {day}: accepted", done["accepted"], done["reasons"])
