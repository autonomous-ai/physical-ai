#!/usr/bin/env python3
"""`act_ends.py` against what the lamp's own program makes of the same message. `python3 -B act-ends-test.py`"""
import base64
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import act_ends  # noqa: E402


def load(name, *path):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, *path))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def act(ident, status, kind="move", **more):
    return {"id": ident, "status": status, "kind": kind, "what": "move.look_up", "cause": "l-1", "at_us": 7, "took_ms": 3, **more}


def row(topic, payload, n):
    return json.dumps({"n": n, "recv_us": n * 1_000_000, "header": {"topic": topic, "at_us": n * 1_000_000, "at_unix_ms": n * 1000, "source": "body"},
                       "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()}) + "\n"


class Ends(unittest.TestCase):
    def test_an_end_has_the_names_it_had(self):
        for status, more, went in (("done", {}, "did"), ("failed", {"why": "x"}, "failed"), ("stopped", {"by": "person"}, "cut"),
                                   ("stopped", {"began": False}, "dropped")):
            end = act_ends.end_of(act("a", status, **more))
            self.assertEqual((end["ask"], end["cause"], end["who"], end["what"], end["outcome"]), ("a", "l-1", "body", "move.look_up", went))
            self.assertEqual((end["why"], end["by"]), (more.get("why"), more.get("by")))
        for kind, who in act_ends._WHO.items():
            self.assertEqual(act_ends.end_of(act("a", "done", kind))["who"], who)
        self.assertEqual(act_ends.end_of(act("a", "done", "speech", heard=4))["heard"], 4)
        for goes_on in ("waits", "started"):
            self.assertIsNone(act_ends.end_of(act("a", goes_on)))

    def test_each_ask_has_one_end_wherever_it_is_told(self):
        old = {"ask": "both", "who": "body", "what": "move.nod", "outcome": "did"}
        told = [("act/progress", act("both", "done")), ("robot/outcome", old), ("act/progress", act("new", "started")),
                ("act/progress", act("new", "done")), ("act/progress", act("new", "failed"))]
        self.assertEqual([(place, end["ask"], end["outcome"]) for place, end in act_ends.ends_beside(told)], [(3, "new", "did")])

    def test_the_kinds_are_the_lamps_own(self):
        with open(os.path.join(HERE, "../crates/msgs/src/act_progress.rs"), encoding="utf-8") as source:
            code = source.read()
        ends = code[code.index("pub fn end(&self)"):]
        pairs = {line.strip().rstrip(",") for line in ends[:ends.index("})")].splitlines() if "ActSort::" in line}
        self.assertEqual({f"ActSort::{kind.capitalize()} => Actor::{who.capitalize()}" for kind, who in act_ends._WHO.items()}, pairs)

    def test_every_reader_finds_an_end_that_stands_on_act_progress_alone(self):
        rows = [row("act/progress", act("d-1-1", "started"), 1), row("act/progress", act("d-1-1", "done"), 2)]
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "rec.jsonl")
            with open(path, "w", encoding="utf-8") as out:
                out.writelines(rows)
            check = load("check", "brain-v3-acceptance", "check.py")
            found = check.on(check.read(path), "robot/outcome")
            self.assertEqual([(m.payload["ask"], m.payload["outcome"], m.at_us, m.source) for m in found], [("d-1-1", "did", 2_000_000, "body")])
        why = load("why", "brain-v3-why", "why.py")
        self.assertEqual([m.payload["ask"] for m in why.Recording(why.read(rows)[0]).outcomes], ["d-1-1"])
        side = load("lamp_side", "brain-v3-bench", "lamp_side.py")
        self.assertEqual([(t, p["ask"]) for _, t, p in side.read_recording(rows).messages if t == "robot/outcome"], [("robot/outcome", "d-1-1")])

    def test_a_script_sent_to_a_lamp_has_it_in_front(self):
        """As the bench sends them: on a lamp there is no file beside them."""
        bench, watch = load("bench", "brain-v3-bench", "bench.py"), load("live_watch", "brain-v3-bench", "live_watch.py")
        for code in (bench.side_code(), watch.side_code()):
            with tempfile.TemporaryDirectory() as folder:
                went = subprocess.run([sys.executable, "-I", "-"], input=code, capture_output=True, text=True, cwd=folder)
            self.assertNotIn("Error", went.stderr)


if __name__ == "__main__":
    unittest.main()
