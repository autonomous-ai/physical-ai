"""Synthetic checks. python3 -IB test_ask_timing.py"""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ask_timing import measure, TARGETS


def run(number=4, start=1_300_000, extra=(), omit=(), what="act.nod"):
    cases = [{"id": f"asks-{number:02}", "said": [{"from": 1000}]},
             {"id": "asks-32", "said": [{"from": 9000}]}]
    rows = [
        ("hearing/line", dict(line="secret")),
        ("mind/decision", dict(id="secret-id", cause="line", cause_id="secret")),
        ("voice/saying", {"of": "secret-voice", "from": 0, "to": 25, "at": 0, "words": "secret"}),
        ("speaker/played", {"of": "secret-voice", "from": 0, "to": 10, "level": 0,
                            "start_us": 980_000, "end_us": 1_000_000}),
        ("speaker/played", {"of": "secret-voice", "from": 10, "to": 25, "level": .2,
                            "start_us": 1_000_000, "end_us": 1_020_000}),
        ("voice/line", dict(ask="secret-voice", answers="secret", text="secret")),
        ("act/progress", dict(id="a", kind="move", status="started", at_us=start,
                              cause="secret-id", asked_by="secret", what=what))]
    bus = [dict(at=1100 if i < 2 else 9100, t=t, b=b)
           for i, (t, b) in enumerate(rows+list(extra)) if i not in omit]
    output = list(measure(cases, bus))
    assert "secret" not in str(output)
    assert output[-1] == "asks-32 n/a"
    return output[1]


class Check(unittest.TestCase):
    def test_cross_boundary(self):
        self.assertIn("within[280000,300000]", run())
        self.assertIn("within[-220000,-200000]", run(start=800_000))

    def test_edge(self):
        self.assertIn("within[1980000,2000000]", run(start=3_000_000))
        self.assertIn("?[1999999,2019999]", run(start=3_019_999))
        self.assertIn("late[2000001,2020001]", run(start=3_020_001))

    def test_end_is_unknown(self):
        done = ("act/progress", dict(id="b", kind="light", status="done",
                what="light.white", asked_by="secret", at_us=4_500_000))
        self.assertIn("white=?no-start up=within", run(22, what="move.aim_up", extra=[done]))

    def test_unrelated(self):
        wrong = ("act/progress", dict(id="b", kind="move", status="started",
                 what="move.nod", asked_by="secret", cause="other", at_us=1_000_001))
        self.assertIn("?no-match", run(what="act.tilt", extra=[wrong]))
        self.assertIn("?no-link", run(omit=[0]))

    def test_repeats(self):
        shakes = [("act/progress", dict(id=f"b-m{i}", kind="move", status="started",
                  what="act.headshake", asked_by="secret", at_us=2_000_000+i)) for i in range(2)]
        text = run(21, extra=shakes)
        self.assertEqual(text.count("marked:within"), 2)
        self.assertIn("nod=within", text)

    def test_missing_or_hidden_sound(self):
        self.assertIn("?sound", run(omit=[3]))
        self.assertIn("?sound", run(omit=[5]))
        self.assertIn("?cut-or-private", run(extra=[
            ("voice/line", dict(ask="secret-voice", answers="secret", private_read=True))]))

    def test_all_cases(self):
        self.assertEqual(len(TARGETS), 34)
        self.assertEqual([i for i in range(1, 34) if not TARGETS[i]], [28, 29, 31, 32, 33])
        for i in range(1, 32):
            self.assertTrue(run(i).startswith(f"asks-{i:02} "))


if __name__ == "__main__":
    unittest.main()
