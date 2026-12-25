#!/usr/bin/env python3
"""count.py on a small recording made here."""
import base64
import contextlib
import importlib.util
import io
import json
import pathlib
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("count", pathlib.Path(__file__).resolve().parent / "count.py")
count = importlib.util.module_from_spec(spec)
spec.loader.exec_module(count)


def row(topic, payload):
    return json.dumps({"header": {"topic": topic}, "payload_b64": base64.b64encode(json.dumps(payload).encode()).decode()})


def stt(model, why, took_ms, **more):
    return row("voice/stt", {"model": model, "open": False, "why": why, "request": 1, "took_ms": took_ms, **more})


def line(name, words, why=None):
    called = {"open": bool(why), "why": why}
    return [row("hearing/line", {"line": name, "final": True, "words": words, "sound": {"for_ms": 30_000}}),
            row("call/verdict", {"line": name, "called": called, "settled": True})]


class Count(unittest.TestCase):
    def test_a_day_is_counted_and_no_word_is_told(self):
        rows = [
            "not json \"voice/stt\"",
            row("voice/stt", {"model": "nova", "open": True, "why": "line", "request": 1}),
            stt("nova", "line", 60_000), stt("parakeet", "line", 120_000), stt("parakeet", "line", 60_000),
            stt("nova", "reread", 500, used=True), stt("nova", "reread", 900, used=False),
            *line("l-1", "SECRET one", "for_me"), *line("l-2", "SECRET two"), *line("l-3", None),
            row("world/state", {"happened": [{"ref": "l-1", "heard": {"words": "SECRET one"}}, {"ref": "e-1"}]}),
        ]
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder, "recording.jsonl")
            path.write_text("\n".join(rows) + "\n")
            told = io.StringIO()
            with contextlib.redirect_stdout(told):
                self.assertEqual(count.main([str(path)]), 0)
        told = told.getvalue()
        for expected in ("| nova | 1 | 1.0 |", "| parakeet | 2 | 3.0 |",
                         "Read again by nova: 2, its words used 1 times; 700 ms in the middle, 900 ms at most.",
                         "| for_me | 1 | 1 | 0.5 |", "| the room | 2 | 1 | 1.0 |",
                         "In the world view: 1 of 2 lines with words."):
            self.assertIn(expected, told)
        self.assertNotIn("SECRET", told)


if __name__ == "__main__":
    unittest.main()
