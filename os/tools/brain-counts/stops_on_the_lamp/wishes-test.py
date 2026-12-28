#!/usr/bin/env python3
"""`python3 -B wishes-test.py`: the reader on made-up cases, and the list's own form."""
import json, pathlib
import make_wishes, wishes

def played(*at): return [{"t": "speaker/played", "at": one, "b": {"level": 0.2}} for one in at]
def act(at, what, status="done"): return {"t": "act/progress", "at": at, "b": {"what": what, "status": status}}
def line(at, name): return {"t": "hearing/line", "at": at, "b": {"line": name, "final": True, "words": "x"}}
SET = {"id": "set-01", "said": [{"from": 0, "to": 1}], "events": [act(5, "set_timer")]}
def wish(*events, into=True): return {"id": "wish-01", "said": [{"from": 0, "to": 1}, {"from": 10_000, "to": 11_000, "into": into}], "events": list(events)}
def one(*cases): return wishes.read(cases)[0]

said = one(SET, wish(*played(10_500, 11_400, 14_000), line(12_500, "word-9"), act(13_800, "cancel_reminder")))
assert said == {"id": "wish-01", "counts": True, "ended": True, "gone_ms": 2_800, "by": "the mind's"}, said
went_on = one(SET, wish(*played(*range(10_000, 20_000, 200)), line(12_500, "ear-line-3"), act(9_000, "cancel_reminder")))
assert (went_on["ended"], went_on["gone_ms"], went_on["by"]) == (False, None, "the ears'"), went_on
lost = one(SET, wish(*played(10_500), act(12_000, "cancel_reminder", "failed")))
assert (lost["ended"], lost["gone_ms"], lost["by"]) == (True, None, "none"), lost
assert not one(wish(*played(10_500)))["counts"] and not one(SET, wish(into=False))["counts"]
assert not one({**SET, "events": []}, wish())["counts"]
assert "**1**" in wishes.table([said, went_on, lost])
kept = json.loads(pathlib.Path(__file__).with_name("wishes.json").read_text())
assert kept == make_wishes.cases() and [case["kind"] for case in kept] == ["set", "wish", "clear"] * 8
assert len({case["id"] for case in kept}) == 24
print("OK")
