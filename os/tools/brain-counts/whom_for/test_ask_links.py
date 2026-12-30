"""Synthetic public events only. python3 -IB test_ask_links.py"""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ask_links import trace


def sample(*events):
    cases = [{"id": f"asks-{n}", "said": [{"from": n}]} for n in (15, 16)]
    bus = [("hearing/line", dict(line="private-line")),
           ("mind/decision", dict(cause="line", cause_id="private-line",
                                  id="private-id", acts=[])), *events]
    result = "\n".join(trace(cases, [dict(t=t, at=15+i, b=json.dumps(b))
                                     for i, (t, b) in enumerate(bus)]))
    assert "private-line" not in result and "private-id" not in result
    return result


mark = ("act/request", dict(id="private-id-m1", cause="private-line",
                            action=dict(kind="act", what="scanning")))
progress = ("act/progress", dict(id="private-id-m1", kind="move", what="act.scanning",
                                 cause="private-line"))


class Trace(unittest.TestCase):
    def test_cross_case_and_repeat(self):
        out = sample(progress, mark, progress,
                     ("mind/decision", dict(cause="line", cause_id="private-line",
                       id="private-id", acts=[dict(actor="body", setting="scanning")])))
        self.assertIn("asks-15 target=right decisions=1\n  last=scanning", out)
        self.assertEqual(out.count("mark request=scanning(L/-) progress=scanning(L/-)"), 1)
        self.assertIn("asks-16 target=left decisions=0", out)

    def test_call_without_topic(self):
        out = sample(("act/progress", dict(id="private-id-a1", cause="private-line",
                     asked_by="private-line", kind="move", what="move.aim_left")))
        self.assertIn("call progress=aim_left(L/L)", out)
        self.assertNotIn("request=", out)

    def test_unrelated_and_unknown(self):
        out = sample(("act/progress", dict(id="other", cause="unrelated",
                                           kind="move", what="move.aim_right")),
                     ("act/request", dict(id="private-id-m3", cause="unrelated",
                                          action=dict(kind="act", what="secret"))))
        self.assertIn("mark request=other(X/-)", out)
        self.assertNotIn("secret", out)
        self.assertNotIn("aim_right", out)

    def test_withheld_once(self):
        out = sample(mark, ("mind/decision", dict(cause="line", cause_id="private-line",
                                                  id="private-id", withheld="secret")))
        self.assertIn("?private-or-ambiguous", out)
        self.assertNotIn("scanning", out)


if __name__ == "__main__":
    unittest.main()
