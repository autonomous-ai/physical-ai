#!/usr/bin/env python3
"""How does the talk ask for its gestures, and how many are lost because the lamp is still turning to whoever spoke?

    nods_alone.py --test
    nods_alone.py BUS.jsonl[.gz] [MORE …]     # no model, seconds; numbers, times and codes, no word

"Hey Lamp, just nod." can end in no nod: an answer that is a gesture and no word names neither a phrase nor who asked, so `pai-act` passed it over as `busy` while the head turned to them
(Radio on #13196, 30 December, met on the virtual lamp). Three ways the talk asks for a move or an act:

- `with the tool`: it names whose line it is (`asked_by`, `answers`)
- `in its words`: it stands at a phrase of the answer (`when`)
- `alone`: neither. These are the ones `b23a027f88` lets wait

Of each: how many, how many were made, and why the others weren't. **What counts is the last column of `alone`: passed over as `busy` with a look to somebody under way.**

**Bar, set before the first run:** one such in the record and more, and the mend is worth its place on a lamp; none in 20 and more that stood alone, and it's an oddity of a made-up scene; fewer than 20, it shows nothing."""
import collections
import contextlib
import datetime
import gzip
import io
import json
import sys
import tempfile

TOPICS = ("act/request", "act/turns", "robot/outcome")
WAYS = ("with the tool", "in its words", "alone")
ZONE = datetime.timezone(datetime.timedelta(hours=7))


def rows_of(paths):
    for path in paths:
        with (gzip.open(path, "rt") if str(path).endswith(".gz") else open(path)) as lines:
            for line in lines:
                if not any(topic in line for topic in TOPICS):
                    continue
                try:
                    one = json.loads(line)
                except ValueError:
                    continue
                topic, at, body = one.get("t", one.get("topic")), one.get("at", one.get("at_unix_ms")), one.get("b", one.get("body"))
                if topic in TOPICS and at is not None and isinstance(body, dict):
                    yield at / 1000 if at > 1e14 else at, topic, body


def way_of(body):
    if body.get("asked_by") or (body.get("action") or {}).get("answers"):
        return "with the tool"
    return "in its words" if body.get("when") else "alone"


def count(paths):
    asks, turns, ends, looks = {}, collections.defaultdict(list), {}, {}
    for at, topic, body in sorted(rows_of(paths), key=lambda one: one[0]):
        if topic == "act/request":
            action = body.get("action") or {}
            if body.get("from") == "talk" and action.get("kind") in ("act", "body"):
                asks.setdefault(body.get("id"), (at, way_of(body)))
            elif body.get("from") == "attention":
                looks.setdefault(body.get("id"), [at, None])
        elif topic == "act/turns":
            turns[body.get("id")].append((body.get("turn"), body.get("why")))
        elif body.get("ask"):
            ends.setdefault(body["ask"], (body.get("outcome"), body.get("why")))
            if body["ask"] in looks:
                looks[body["ask"]][1] = at
    # A look with no end told lasts the two seconds it asks for.
    spans = [(began, ended or began + 2_000) for began, ended in looks.values()]
    out = {way: collections.Counter() for way in WAYS}
    lost = []
    for ident, (at, way) in asks.items():
        went, why = ends.get(ident) or next(((turn, why) for turn, why in turns[ident] if turn == "passed"), (None, None))
        out[way]["asked"] += 1
        if went == "did":
            out[way]["made"] += 1
        elif why == "busy":
            looking = any(began <= at <= ended for began, ended in spans)
            out[way]["busy, a look under way" if looking else "busy, something else"] += 1
            if looking:
                lost.append((at, way))
        else:
            out[way]["another reason, or no end told"] += 1
    return out, lost


def show(out, lost):
    columns = ("asked", "made", "another reason, or no end told", "busy, something else", "busy, a look under way")
    print(f"| the talk asks for a move or an act | {' | '.join(columns)} |\n|---|{'---:|' * len(columns)}")
    for way in WAYS:
        print(f"| {way} | {' | '.join(str(out[way][column]) for column in columns)} |")
    alone = out["alone"]
    verdict = "worth its place" if alone["busy, a look under way"] else "an oddity of a made-up scene" if alone["asked"] >= 20 else "shows nothing: fewer than 20 stood alone"
    print(f"\n**By the bar: {verdict}.**")
    for at, way in lost:
        print(f"- {datetime.datetime.fromtimestamp(at / 1000, ZONE):%d %b %H:%M:%S}, {way}")
    return verdict


def test():
    def play(*rows, times=1):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as file:
            for n in range(times):
                for at, topic, body in rows:
                    body = {**body, **{key: f"{body[key]}-{n}" for key in ("id", "ask") if key in body}}
                    file.write(json.dumps({"t": topic, "at": 1_767_000_000_000 + n * 60_000 + at, "b": body}) + "\n")
            file.flush()
            out, lost = count([file.name])
            with contextlib.redirect_stdout(io.StringIO()):
                return out, lost, show(out, lost)

    def nod(more=None, end=("dropped", "busy")):
        return (400, "act/request", {"id": "d-m1", "from": "talk", "action": {"kind": "act", "what": "nod"}, **(more or {})}), (410, "robot/outcome", {"ask": "d-m1", "outcome": end[0], "why": end[1]})
    look = (0, "act/request", {"id": "look", "from": "attention", "action": {"kind": "body", "what": "look"}}), (1_600, "robot/outcome", {"ask": "look", "outcome": "did"})
    out, lost, verdict = play(*look, *nod())
    assert out["alone"]["busy, a look under way"] == len(lost) == 1 and verdict == "worth its place"
    assert play(*nod())[0]["alone"]["busy, something else"] == 1
    # The look was over before.
    assert play(look[0], (100, *look[1][1:]), *nod())[0]["alone"]["busy, something else"] == 1
    assert play(*look, *nod({"asked_by": "line-1"}))[0]["with the tool"]["asked"] == 1
    assert play(*look, *nod({"when": {"phrase": 1}}))[0]["in its words"]["busy, a look under way"] == 1
    assert play(*look, *nod(end=("did", None)))[2].startswith("shows nothing") and play(*look, *nod(end=("did", None)), times=20)[2].startswith("an oddity")
    # Passed over with no end told: its turn says why.
    assert play(*look, nod()[0], (405, "act/turns", {"id": "d-m1", "turn": "passed", "why": "busy"}))[1]
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] in ([], ["--test"]):
        test()
    else:
        show(*count(sys.argv[1:]))
