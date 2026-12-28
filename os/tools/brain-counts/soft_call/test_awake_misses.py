"""Synthetic runner records for the row 1 join."""
import base64
import gzip
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

from awake_misses import credited, detector, load, show, trace


def event(topic, at=2500, **body):
    return {"t": topic, "at": at, "b": body}


def play(*events, key="st-kar-1"):
    return {"said": [{"from": 1000, "to": 2200}], "events": list(events), "id": key}


LINE = event("hearing/line", line="a", final=True, words="Lamp, what time is it?")
ANSWER = event("mind/decision", 5600, cause="line", cause_id="a", said=True, over="whole")


class TestAwake(unittest.TestCase):
    def test_first_last_and_reversal(self):
        c = play(ANSWER, LINE, event("hearing/line", 1800, line="a", words="Lynn"),
                 event("call/verdict", 2600, line="a", settled=False, called={"open": False}),
                 event("call/verdict", 3100, line="a", settled=True, called={"open": True}),
                 event("call/verdict", 4200, line="a", settled=True, called={"open": False}),
                 key="soft15-3-20")
        self.assertEqual(trace(c)[2], [("N/->Y/Q", "Y>N", "whole", True)])

    def test_quiet_is_not_a_reversal(self):
        c = play(LINE, event("call/verdict", line="a", settled=True, called={"open": True}),
                 event("mind/decision", cause_id="a", said=False, quiet="no_words"))
        self.assertEqual(trace(c)[2], [("Y>Y", "Y", "no_words", False)])

    def test_other_line_and_previous_turn(self):
        c = play(ANSWER, LINE, event("hearing/turn", 500, line="a"),
                 event("hearing/line", 600, line="a", words="earlier speech"),
                 event("hearing/line", line="b", final=True, words_unknown=True),
                 event("mind/decision", cause_id="a", said=True, also=["b"]))
        self.assertEqual(trace(c)[2], [("unknown>unknown", "?", "also", False)])
        self.assertEqual(trace(play(ANSWER))[2], [])

    def test_two_clocks(self):
        c = play(event("name/heard", 4700, score=.9, ago_ms=3000),
                 event("name/heard", 2000, score=.3, ago_ms=500))
        self.assertEqual(trace(c), (.3, .9, []))

    def test_original_detector_clock(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "name_heard.jsonl"
            body = json.dumps({"hearing": 1200000, "score": .499}).encode()
            path.write_text(json.dumps({"header": {"at_unix_ms": 5700, "at_us": 5400000},
                                        "payload_b64": base64.b64encode(body).decode()}))
            self.assertEqual(trace(play(), detector(path.parent)), (None, .5, []))

    def test_score_declarations_in_gzip(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "name_heard.jsonl.gz"
            body = json.dumps({"hearing": 1200000, "score": .67}).encode()
            with gzip.open(path, "wt") as f:
                for at in (5700, 9700):
                    print(json.dumps({"topic": "name/heard", "declaration": {}}), file=f)
                    print(json.dumps({"header": {"at_unix_ms": at, "at_us": 5400000},
                                      "payload_b64": base64.b64encode(body).decode()}), file=f)
            self.assertEqual(detector(path.parent), [(1500, .67), (5500, .67)])

    def test_corrupt_scores_still_fail(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "name_heard.jsonl"
            path.write_text('{"payload_b64": ""}')
            with self.assertRaises(KeyError):
                detector(path)

    def test_unambiguous_split_in_either_order(self):
        yes = event("call/verdict", line="a", settled=True, called={"open": True})
        no = event("call/verdict", line="b", settled=True, called={"open": False})
        for at in (1700, 3000):
            empty = event("hearing/line", at, line="b", final=True, words="")
            self.assertTrue(credited(trace(play(LINE, ANSWER, yes, empty, no))[2]))
            self.assertFalse(credited(trace(play(LINE, ANSWER, yes, empty))[2]))
            self.assertFalse(credited(trace(play(LINE, ANSWER, empty, no))[2]))
            other = event("hearing/line", at, line="b", final=True, words="Hello")
            self.assertFalse(credited(trace(play(LINE, ANSWER, yes, other, no))[2]))

    def test_split_and_safe_output(self):
        c = play(LINE, ANSWER, event("hearing/line", line="private", words="private", final=True,
                                     again="coming"))
        stream = io.StringIO()
        with redirect_stdout(stream):
            show({"00": {"soft15-1-00": trace(c)}})
        self.assertIn("said/acted 0 split 1", stream.getvalue())
        self.assertIn("pending", stream.getvalue())
        self.assertNotIn("private", stream.getvalue())

    def test_lists(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "cases.jsonl.gz"
            cases = [play(key=f"st-{v}-{n}") for v in ("sam", "kar", "dan") for n in range(1, 9)]
            cases += [play(key=f"soft15-{n}-{db}") for n in range(1, 6) for db in ("00", "10", "20")]
            def write(items):
                with gzip.open(path, "wt") as f:
                    for item in items:
                        print(json.dumps(item), file=f)
            write([play(key="lo-sam-1"), *cases])
            self.assertEqual(sum(map(len, load([path.parent]).values())), 39)
            with self.assertRaises(ValueError):
                load([path, path])
            write(cases[:-1])
            with self.assertRaises(ValueError):
                load([path])
