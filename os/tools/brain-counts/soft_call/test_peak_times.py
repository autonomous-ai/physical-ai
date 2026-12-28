"""Synthetic name reports. Timestamps deliberately use two clock origins."""
import base64
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

from peak_times import measure, run
from test_awake_misses import LINE, event, play


def report(first, peak, sent, score):
    header = {"at_unix_ms": 1000 + sent, "at_us": 8000000 + sent * 1000}
    body = {"hearing": 8000000 + first * 1000, "ago_ms": sent - peak, "score": score}
    return header, body


def verdict(t, score, line="a"):
    return event("call/verdict", t+1000, line=line, at_us=8000000+t*1000, settled=True,
                 score=score, called={"open": True})


class TestTimes(unittest.TestCase):
    def test_earlier_identifier_later_peak_and_repeat(self):
        reports = [report(-600, 400, 600, .68), report(-600, 400, 1450, .68)]
        self.assertEqual(measure(play(LINE, verdict(1100, .68)), reports),
                         ([None, .68, .68, .68, None], "-600/400/600", "0.68/0.68/Y"))

    def test_report_after_first_verdict(self):
        reports = [report(3000, 2000, 3100, .95)]
        c = play(LINE, verdict(2700, None), verdict(3300, .61),
                 event("name/heard", 4100, score=.95, ago_ms=1100))
        self.assertEqual(measure(c, reports), ([None, .95, None, .95, .95],
                                               "3000/2000/3100", "-/-/Y>0.95/0.61/Y"))

    def test_no_borrowing_between_turns(self):
        c = play(LINE, verdict(3100, .7, "b"), event("hearing/line", line="b", words="another"))
        self.assertEqual(measure(c, [report(2100, 2050, 2100, .7)])[2], "?")
        c = play(LINE, verdict(3100, .7, "b"), event("hearing/line", line="b", words=""))
        self.assertEqual(measure(c, [report(2100, 2050, 2100, .7)])[2], "?")

    def test_full_list(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            h, b = report(1000, 990, 1000, .499)
            msg = {"header": h, "payload_b64": base64.b64encode(json.dumps(b).encode()).decode()}
            (root / "name_heard.jsonl").write_text('{"topic":"name/heard","declaration":{}}\n' + json.dumps(msg))
            path = root / "cases.jsonl"
            path.write_text("\n".join(json.dumps(play(LINE, key=f"st-{v}-{i}"))
                                      for v in ("sam", "dan", "kar") for i in range(1, 9)))
            out = io.StringIO()
            with redirect_stdout(out):
                run(root, root)
            self.assertIn(">=.5 raw out of 24 0 0 0 0 0", out.getvalue())
            self.assertIn("first rounded as moving.py 24", out.getvalue())
            self.assertNotIn("Lamp", out.getvalue())
            path.write_text(json.dumps(play(LINE)))
            with self.assertRaises(ValueError):
                run(root, root)
