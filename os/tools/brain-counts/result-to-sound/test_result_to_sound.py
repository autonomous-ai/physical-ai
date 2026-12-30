"""Synthetic times only. python3 -IB test_result_to_sound.py"""
import base64
from contextlib import redirect_stdout
import gzip
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from result_to_sound import messages, play, records, report


def sample():
    bus = [
        ("hearing/line", {"line": "typed-private", "final": True}),
        ("voice/line", {"ask": "private-s1", "answers": "typed-private"}),
        ("voice/saying", {"of": "private-s1", "at": 0, "from": 0}),
        ("voice/saying", {"of": "private-s1", "at": 0, "from": 0, "to": 60}),
        ("speaker/played", {"of": "private-s1", "from": 0, "to": 20,
                            "start_us": 110000, "end_us": 130000, "level": 0}),
        ("speaker/played", {"of": "private-s1", "from": 20, "to": 40,
                            "start_us": 130000, "end_us": 150000, "level": .02}),
    ]
    day = [dict(by="mind", what=what, id="private", at_us=t, words={"sent": "private"},
                facts=dict(cause="line", cause_id="typed-private", ask=str(t), call="private-tool"))
           for t, what in [(20000, "result"), (30000, "result"), (50000, "ended")]]
    return bus, day


class Reader(unittest.TestCase):
    def test_last_result_first_sound(self):
        bus, day = sample()
        self.assertEqual(play(reversed(bus*2), reversed(day*2), 1),
                         [(("private-tool", "private-tool"), 100000, 120000)])

    def test_wrong_link(self):
        bus, day = sample()
        bus[1][1]["ask"] = "other"
        self.assertEqual(play(bus, day), ["unclear-voice"])
        day[0]["id"] = "other"
        self.assertEqual(play(bus, day), ["ambiguous-decision"])

    def test_missing_data(self):
        bus, day = sample()
        self.assertEqual(play(bus, []), ["no-record"])
        self.assertEqual(play(bus, day[:-1]), ["incomplete-day"])
        self.assertEqual(play(bus, day[-1:]), ["no-result"])
        self.assertEqual(play(bus[:-1], day), ["missing-samples"])
        self.assertEqual(play(bus[:4]+bus[-1:], day), ["unclear-samples"])
        with self.assertRaises(ValueError):
            play(bus, day, 2)

    def test_private_and_cut(self):
        bus, day = sample()
        bus[1][1]["cut"] = True
        self.assertEqual(play(bus, day), ["cut"])
        day[0]["withheld"] = "care"
        self.assertEqual(play(bus, day), ["excluded"])

    def test_overlap(self):
        bus, day = sample()
        day[1]["at_us"] = 135000
        self.assertEqual(play(bus, day), ["overlaps-result"])
        day[1]["at_us"] = 160000
        self.assertEqual(play(bus, day), ["already-speaking"])

    def test_retry_and_boundary(self):
        bus, day = sample()
        bus[3][1]["to"] = 30
        self.assertEqual(play(bus, day), ["unclear-block"])
        bus.append(("voice/saying", {"of": "private-s1", "at": 0, "from": 60}))
        self.assertEqual(play(bus, day), ["unclear-phrase"])

    def test_conflicting_playback(self):
        bus, day = sample()
        bus.append(("speaker/played", dict(bus[-1][1], level=0)))
        self.assertEqual(play(bus, day), ["unclear-samples"])

    def test_two_formats(self):
        bus, day = sample()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with gzip.open(root/"day.0.jsonl.gz", "wt") as f:
                for r in day:
                    print(json.dumps(r), file=f)
            with (root/"bus.jsonl").open("w") as f:
                for n, (t, b) in enumerate(bus):
                    encoded = base64.b64encode(json.dumps(b).encode()).decode()
                    print(json.dumps(dict(header={"topic": t}, payload_b64=encoded)
                                     if n%2 else dict(t=t, b=json.dumps(b))), file=f)
            self.assertEqual(play(messages(root), records([root]), 1), play(bus, day))

    def test_paired_delta_and_redaction(self):
        v = play(*sample())[0]
        out = StringIO()
        with redirect_stdout(out):
            report([v, v, v], [(v[0], 90000, 110000), (("other",), 1, 2), "cut"], 3)
        text = out.getvalue()
        self.assertIn("median ms [-30.000, 10.000]", text)
        self.assertIn("different-calls=1 incomplete=1 measured=1", text)
        self.assertNotIn("private", text)
        self.assertNotIn("other", text)


if __name__ == "__main__":
    unittest.main()
