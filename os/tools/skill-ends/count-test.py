#!/usr/bin/env python3
"""The counting of `count.py`, on made-up recordings."""

import base64
import json
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
S = 1_000_000


def recording(rows, folder):
    path = os.path.join(folder, "r.jsonl")
    with open(path, "w", encoding="utf-8") as out:
        for n, (at, topic, payload) in enumerate(rows):
            data = base64.b64encode(json.dumps(payload).encode()).decode()
            out.write(json.dumps({"n": n, "header": {"at_us": int(at * S), "topic": topic}, "payload_b64": data}) + "\n")
    return path


def heard(at, line, words, open_=True):
    return (at, "hearing/line", {"line": line, "final": True, "called": {"open": open_}, "start_us": 1, "words": words})


def work(at, status, line="l1", number=7, skill="act-it-out"):
    task = {"id": number, "status": status, "line_us": 10 * S, "cause": line, "skill": skill}
    return (at, "tasks/progress", {"store_id": "a", "tasks": [task]})


def act(at, id_, status, kind="move", what="move.nod", task=7):
    return (at, "act/progress", {"id": id_, "status": status, "kind": kind, "what": what, "at_us": int(at * S), "took_ms": 1,
                                 **({"task": task} if task else {})})


def stage(at, stage_, **more):
    return (at, "skills/events", {"skill": "pose", "stage": stage_, "why": "asked", **more})


def run(rows, *args):
    with tempfile.TemporaryDirectory() as folder:
        done = subprocess.run([sys.executable, os.path.join(HERE, "count.py"), recording(rows, folder), *args],
                              capture_output=True, text=True, check=False)
        assert done.returncode == 0, done.stderr
        return done.stdout


def expect(name, output, *parts):
    for part in parts:
        assert part in output, f"{name}: no {part!r} in\n{output}"
    print(f"ok {name}")


LINE = heard(10.0, "l1", "Be a cat.")
WHOLE = [LINE, work(11.0, "started"),
         act(12.0, "a", "started"), act(13.0, "a", "done"),
         act(13.1, "b", "started", what="move.look"), act(14.0, "b", "done", what="move.look"),
         act(14.1, "c", "started"), act(14.5, "c", "failed"),
         act(15.0, "d", "started", "speech", "say"), act(16.0, "d", "done", "speech", "say"),
         work(17.0, "done")]

expect("a skill to its end", run(WHOLE),
       "| act-it-out | pai-tasks | l1 | 1.0 | 2.0 | 2 / 3 | 2 | done | 6.0 | yes | - | 0 |", "1 runs, 1 done", "0 of them started no skill")
assert "Be a cat" not in run(WHOLE), "words are told only when asked for"
expect("the words, when asked for", run(WHOLE, "--words"), "heard: Be a cat.")
expect("an act its asker numbered", run([LINE, work(11.0, "started"), (11.5, "act/request", {"id": "a", "task": 7, "action": {"kind": "body"}}),
                                         act(12.0, "a", "started", task=None), act(13.0, "a", "done", task=None), work(14.0, "done")]), "| 1 / 1 |")


def agents(at, id_):
    return (at, "act/turns", {"id": id_, "from": "agent", "kind": "body", "turn": "given", "at_us": int(at * S)})


# As on the lamp: the body tells the move, and names no work.
BODYS = [agents(12.0, "a"), act(12.0, "a", "started", task=None), act(13.0, "a", "done", task=None)]
LOOK = [act(12.2, "look", "started", task=None), act(12.4, "look", "done", task=None)]
OTHER = (11.2, "tasks/progress", {"store_id": "a", "tasks": [{"id": 8, "status": "started", "line_us": 11 * S}]})
expect("a move the body tells, by the agent's turn", run([LINE, work(11.0, "started"), *BODYS, *LOOK, work(14.0, "done")]), "| 1 / 1 |")
expect("one after its end is its own still", run([LINE, work(11.0, "started"), work(11.5, "done"), *BODYS]), "| 1 / 1 | 1 | done | 0.5 | no | - | 1 |")
expect("with two works it isn't guessed", run([LINE, work(11.0, "started"), OTHER, *BODYS, work(14.0, "done")]), "| 0 / 0 |", "1 acts of an agent can't be told")
expect("one that never ends", run(WHOLE[:-1]), "| no end | - |", "1 runs, 0 done")
STOP = (13.0, "act/request", {"id": "s", "at_us": 13 * S, "action": {"kind": "stop", "what": "voice"}})
expect("a move after the stop is seen", run([LINE, work(11.0, "started"), act(12.0, "a", "started"), STOP, act(13.1, "a", "stopped"),
                                             act(13.2, "b", "started"), work(13.5, "stopped")]), "| stopped | 2.5 | no | - | 1 |")
expect("a stop before it began is no stop of it", run([(9.0, *STOP[1:]), *WHOLE]), "| - | 0 |")
expect("one of `pai-skills`, and its end told", run([heard(10.0, "l2", "Sit down."), stage(10.5, "triggered"), stage(11.5, "done"),
                                                     (12.0, "voice/line", {"text": "There.", "by": "lamp", "source": "reply"})]),
       "| pose | pai-skills | - | 0.0 | - | - | - | done | 1.0 | - | 0.5 | - |", "1 of them started no skill")
expect("one the policy refused isn't done", run([stage(10.5, "triggered"), stage(10.6, "answered", allowed=False)]), "| refused |", "0 done")
expect("a line not for the lamp isn't counted", run([heard(10.0, "l3", "Pass the salt.", open_=False)]), "0 lines for the lamp")
JUDGED = (10.2, "call/verdict", {"line": "l4", "called": {"open": True, "why": "name"}, "settled": True})
expect("a line judged to be for the lamp is", run([heard(10.0, "l4", "Hey Lamp, nod.", open_=False), JUDGED]), "1 lines for the lamp, 1 of them")
