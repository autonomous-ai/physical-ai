#!/usr/bin/env python3
"""`faced-check.py` on made-up recordings: `python3 -B -I faced-check-test.py`."""
import base64
import contextlib
import importlib.util
import io
import json
import os
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("faced_check", os.path.join(HERE, "faced-check.py"))
faced = importlib.util.module_from_spec(spec)
spec.loader.exec_module(faced)
S = 1_000_000


def run(faces, listening="for me: a private thing", answers="l-1", step_at=104 * S, why=None):
    """A 2 s line from 100 s, looked at every 0.25 s; `faces(at)` gives (id, facing, state, from) at `at` seconds."""
    said = [(100 * S, "hearing/turn", {"line": "l-1", "state": "speaking", "since_us": 100 * S}),
            (102 * S, "hearing/turn", {"line": "l-1", "state": "ended", "since_us": 102 * S})]
    for n in range(11):
        at = n * 0.25
        said.append((int((100 + at) * S), "humans/faces/tracked", {"faces": [
            {"id": i, "facing": f, "speaking": {"state": s, "score": 0.1, "from": o}} for i, f, s, o in faces(at)]}))
    said.append((step_at, "thought/step", {"id": "s-1", "answers": {"listening": listening},
                                           "actions": [{"kind": "talk", "what": "secret", "answers": answers}]}))
    said.append((step_at + 1, "call/verdict", {"line": "l-1", "called": {"open": bool(why), "why": why}}))
    said.sort(key=lambda row: row[0])
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "rec.jsonl")
        with open(path, "w", encoding="utf-8") as out:
            for n, (at, topic, payload) in enumerate(said):
                out.write(json.dumps({"n": n, "recv_us": at, "header": {"topic": topic, "at_us": at},
                                      "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()}) + "\n")
        text = io.StringIO()
        with contextlib.redirect_stdout(text):
            faced.main([path])
    return text.getvalue()


ALONE = staticmethod(lambda at: [("f1", True, "yes", "heard")])


class FacedCheck(unittest.TestCase):
    alone = ALONE

    def test_a_called_line_says_why_and_no_words(self):
        text = run(self.alone, why="faced")
        self.assertIn("CALLED faced", text)
        self.assertIn("1 called, 1 of them with no name", text)
        for word in ("private", "secret", "f1", "l-1"):
            self.assertNotIn(word, text)

    def test_each_failed_part_is_named(self):
        for faces, more, wanted in [
            (lambda at: [], {}, "nobody in view"),
            (lambda at: [("f1", True, "no", "mesh")], {}, "nobody seen speaking"),
            (lambda at: [("f1", False, "yes", "heard")], {}, "turned away"),
            (lambda at: [("f1", True, "yes", "mesh"), ("f2", True, "yes", "mesh")], {}, "two people speaking"),
            (lambda at: [("f1", True, "yes" if at < 0.75 else "no", "heard")], {}, "lips didn't match"),
            (self.alone, {"listening": "he reads aloud"}, 'no "for me:"'),
            (self.alone, {"answers": "l-9"}, "no step answered it"),
            (self.alone, {"step_at": 111 * S}, "step too late"),
        ]:
            text = run(faces, **more)
            self.assertIn("not called", text)
            self.assertIn(wanted, text)


if __name__ == "__main__":
    unittest.main()
