"""Offline regression checks for second_reply.py."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from second_reply import prefix, report


def run(*extra, counts=False):
    heard = (1100, "hearing/line", dict(line="private-one", start_us=1050000,
             final=True, words="what time is it", sound=dict(for_ms=700)))
    cases = [dict(id="older-01", said=[{"from":1000, "to":1950,
             "words":"Hey Lamp what time is it"}, {"from":3000, "to":3800,
             "words":"Hey Lamp go on"}])]
    verdict = (2000, "call/verdict", dict(line="private-one", at_us=2000000,
               settled=True, called=dict(open=True)))
    out = list(report(cases, [heard, verdict, *extra], counts))
    for phrase in ("private", "what time", "Lamp"):
        assert phrase not in str(out)
    return out[1:]


reply = (4010, "voice/line", dict(ask="private-d-s2", answers="private-one",
                                text="private", cut=True))
played = (4000, "speaker/played", {"of":"private-d-s2", "level":.5, "from":0,
                                 "to":300, "start_us":3980000, "end_us":4000000})


class Checks(unittest.TestCase):
    def test_lost_opening_and_late_reply(self):
        one, two = run(reply, played)
        self.assertIn("miss=1,2/6+0 v=yes@1000 reply=play.cut.own@3000", one)
        self.assertIn("no-line", two)

    def test_silence(self):
        one, _ = run(reply, (4000, played[1], dict(played[2], level=0)))
        self.assertIn("reply=?.cut", one)
        self.assertIn("sound=?/?", one)

    def test_progress(self):
        one, _ = run(reply, (4010, "act/progress", dict(kind="speech",
                     id="private-d-s2", heard=3)))
        self.assertIn("reply=heard.cut", one)

    def test_joined(self):
        one, _ = run((2500, "mind/decision", dict(id="private-d", cause="line",
                     cause_id="other", also=["private-one"])), played,
                     (4010, reply[1], dict(reply[2], answers="other")))
        self.assertIn("play.cut.shared", one)

    def test_multiple_and_settled_no(self):
        one, _ = run((2070, "call/verdict", dict(settled=True, line="private-one",
                     called=dict(open=False))), (2100, "hearing/line",
                     dict(line="private-two", final=True, words="hey lamp")))
        self.assertIn("v=yes@1000,no@1070", one)
        self.assertIn(" | L2", one)

    def test_live_speech(self):
        one, _ = run((900, "voice/state", dict(state="speaking")),
                     (1020, played[1], dict(played[2], start_us=990000, end_us=1010000)))
        self.assertIn("state=+ sound=10/?", one)
        self.assertIn("reply=-", one)

    def test_prefix(self):
        b = {"text": "  Morning! Still here."}
        self.assertEqual(prefix(b, {6}), "6/18:first=no")
        self.assertEqual(prefix(b, {7}), "7/18:first=yes")
        self.assertEqual(prefix(b, set()), "unknown")
        self.assertEqual(prefix(b, {7, 12}), "unknown")
        self.assertEqual(prefix(b, {19}), "19/18:conflict")

    def test_terminal_count(self):
        def progress(ask, status, heard):
            return 4200, "act/progress", dict(kind="speech", id=ask, status=status, heard=heard)
        one, _ = run(reply, played, progress("other", "done", 7),
                     progress("private-d-s2", "started", 0), counts=True)
        self.assertIn("heard=unknown", one)
        one, _ = run(reply, played, progress("private-d-s2", "stopped", 4), counts=True)
        self.assertIn("heard=4/7:first=no", one)

    def test_withheld(self):
        one, _ = run(played, reply, (5000, "mind/decision", dict(cause="line",
                     id="private-d", cause_id="private-one", withheld=True)))
        self.assertIn("withheld", one)
        self.assertNotIn("miss=", one)


if __name__ == "__main__":
    unittest.main()
