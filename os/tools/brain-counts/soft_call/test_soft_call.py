"""Synthetic records only. Run python3 -B -m unittest test_soft_call."""
import base64
import io
import json
import unittest
from contextlib import redirect_stdout

from soft_call import cases, events, show, trace, trials

WORDS = "Hey Lamp, what time is it?"
OPEN = (100, "hearing/turn", {"line": "a", "state": "speaking"})
YES = (3600, "call/verdict", {"line": "a", "settled": True, "called": {"open": True}})
REPLY = (7200, "voice/line", {"answers": "a", "by": "lamp", "text": "Never print this."})


def final(words=WORDS, **fields):
    return 3400, "hearing/line", dict(line="a", final=True, words=words, **fields)


def result(*rows):
    return trace(rows, 0, 3000)[0]


class TestCalls(unittest.TestCase):
    def test_denominator(self):
        rows = [(0, "gate/senses", {"open": True}), (100, "ears/level", {"floor_db": -59, "level_db": -51}),
                (500, "ears/level", {"floor_db": -58, "level_db": -12, "own_voice": True})]
        status, report = trace(rows, 0, 3000)
        self.assertEqual("no-turn-observed", status)
        self.assertEqual("8.0", report["base"])
        self.assertEqual("?", trace([], 0, 3000)[1]["base"])
        self.assertEqual("gate-closed", result((0, "gate/senses", {"open": False})))

    def test_turn_reader_and_address(self):
        self.assertEqual("no-final", result(OPEN))
        self.assertEqual("reader-error", result(OPEN, final(None, words_unknown=True)))
        self.assertEqual("no-words", result(OPEN, final(None)))
        self.assertEqual("changed-words", result(OPEN, final("Hey Lamp what is it"), YES, REPLY))
        self.assertEqual("no-settled-verdict", result(OPEN, final(), (3600, YES[1], dict(YES[2], settled=False))))
        no = (3600, YES[1], dict(YES[2], called={"open": False}))
        self.assertEqual("address-rejected", result(OPEN, final("hey Lynn what time is it"), no))
        self.assertEqual("no-reply-observed", result(OPEN, final(), no, YES))
        self.assertEqual("whole", result(OPEN, final(), no, YES, REPLY))
        self.assertEqual("cut", result(OPEN, final(), YES, REPLY,
                                        (8000, "mind/decision", {"cause": "line", "cause_id": "a", "over": "cut"})))

    def test_second_read_and_split(self):
        first = final("Hey", again="coming")
        self.assertEqual("reread-pending", result(OPEN, first, YES))
        self.assertEqual("whole", result(OPEN, first, final(again="better"), YES, REPLY))
        name = (960, "hearing/line", {"line": "n", "final": True, "words": "Hey Lamp"})
        self.assertEqual("no-settled-verdict", result(name, OPEN, final("What time is it?"),
                                                     (4000, YES[1], dict(YES[2], line="n"))))
        self.assertEqual("multiple-turns", result(name, OPEN, final(None)))

    def test_clocks_and_identity(self):
        other = (4500, REPLY[1], dict(REPLY[2], answers="x"))
        intervals = [(0, 3000, "soft"), (6000, 9000, "control")]
        rows = [OPEN, (1150, "name/heard", {"ago_ms": 80, "score": .93}), final(), YES, other, REPLY]
        raw = [json.dumps({"header": {"at_unix_ms": at, "topic": topic},
                           "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})
               for at, topic, body in rows]
        compact = [json.dumps({"t": t, "at": at, "b": b}) for at, t, b in rows]
        for encoded in (raw, compact):
            results = list(trials(list(events(encoded, intervals)), intervals))
            self.assertEqual(["no-reply-observed", "no-turn-observed"], [s for _, (s, _) in results])
            self.assertEqual("0.93", results[0][1][1]["name"])

    def test_case_and_safe_output(self):
        play = {"words": WORDS, "at_s": 0, "to_s": 3}
        rows = [(at/1000, t, b) for at, t, b in (OPEN, final(), YES, REPLY)]
        stream = io.StringIO(json.dumps([{"said": [play], "events": r} for r in [[], rows]]))
        text = io.StringIO()
        with redirect_stdout(text):
            show(cases(stream))
        self.assertIn("'plays': 2", text.getvalue())
        self.assertIn("'intact+addressed+whole': 1", text.getvalue())
        self.assertNotIn("Lamp", text.getvalue())
        self.assertNotIn("Never", text.getvalue())


if __name__ == "__main__":
    unittest.main()
