"""Synthetic cases. python3 -IB test_ask_lines.py"""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ask_lines import trace


def check(*records):
    cases = [dict(id="asks-07", said=[{"from": 1000, "to": 2000}]),
             dict(id="asks-08", said=[{"from": 4000, "to": 4500}])]
    rows = [dict(at=at, t=t, b=b) for at, t, b in records]
    result = "\n".join(trace(cases, rows))
    assert "secret" not in result
    return result


line = 1100, "hearing/line", dict(line="secret", final=True, words="shake your head secret")
reply = 5000, "voice/line", dict(answers="secret", ask="voice-secret", text="secret")
sound = 4800, "speaker/played", {"of": "voice-secret", "level": .2, "from": 0, "to": 1}


class Test(unittest.TestCase):
    def test_final_no(self):
        out = check(line, (1300, "call/verdict", dict(line="secret", settled=False,
                                                      called=dict(open=True))),
                    (1400, "call/verdict", dict(line="secret", settled=True,
                                               called=dict(open=False))))
        self.assertIn("final=words positions=3,4,5 settled=- mind=-", out)

    def test_no_words(self):
        out = check((1100, "hearing/line", dict(line="secret", words="shake")),
                    (1200, "hearing/line", dict(line="secret", final=True, words_unknown=True)))
        self.assertIn("final=unknown positions=-", out)

    def test_late_and_also(self):
        out = check(line, (4200, "mind/decision", dict(id="secret-id", cause="line",
                    cause_id="secret", also=["second-secret"], said=True)),
                    (1200, "hearing/turn", dict(line="second-secret", state="ended", words=True)),
                    sound, reply)
        self.assertIn("mind=direct", out)
        self.assertIn("mind=also", out)
        self.assertEqual(out.count("replies=1 played=1"), 2)

    def test_another_sound_is_not_a_reply(self):
        self.assertIn("replies=1 played=0", check(line, reply,
            (4900, "speaker/played", {"of": "other", "level": .9, "from": 0, "to": 8})))

    def test_sound_crosses_boundary(self):
        out = check((4600, "hearing/line", dict(line="secret", start_us=900000,
                    sound=dict(for_ms=800), final=True, words="head")),
                    (4700, "call/verdict", dict(at_us=4700000, line="secret", settled=True)))
        self.assertIn("sound=-100/800", out)

    def test_hidden(self):
        out = check(line, reply, sound, (5200, "mind/decision", dict(id="secret-id",
                    cause="line", cause_id="secret", withheld="secret")))
        self.assertIn("withheld", out)
        self.assertNotIn("positions=", out)


if __name__ == "__main__":
    unittest.main()
