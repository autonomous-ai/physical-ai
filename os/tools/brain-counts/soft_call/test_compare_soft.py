"""Synthetic matched runner folders. No model or playback."""
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

from compare_soft import compare
from soft15 import order


def sample(path, start, missed=1, wrong_voice=False):
    path.mkdir()
    with (path/"cases.jsonl").open("w") as cases, (path/"bus.jsonl").open("w") as bus:
        for i, (key, voice, loss) in enumerate(order()):
            t = start + i * 70000
            play = {"from": t, "to": t+2200, "voice": "wrong" if wrong_voice else voice}
            print(json.dumps(dict(id=key, said=[play])), file=cases)
            if loss == 20 and key == f"soft15-{missed}-20":
                continue
            for offset, topic, fields in [
                (100, "hearing/turn", dict(line=key, state="speaking")),
                (900, "name/heard", dict(score=.8, ago_ms=20)),
                (2400, "hearing/line", dict(line=key, final=True, person_sure=0,
                                           words="Hey Lamp what time is it?", sound={"heard_by":"nova"})),
                (2700, "call/verdict", dict(line=key, settled=True, called={"open": True})),
                (6300, "voice/line", dict(answers=key, by="lamp", text="private")),
            ]:
                print(json.dumps(dict(at=t+offset, t=topic, b=fields)), file=bus)
    return path


class TestPairs(unittest.TestCase):
    def test_same_total_different_voices(self):
        with tempfile.TemporaryDirectory() as d:
            before = sample(Path(d)/"first", 10000)
            after = sample(Path(d)/"second", 2000000, missed=3)
            out = io.StringIO()
            with redirect_stdout(out):
                compare(before, after)
            self.assertIn("20 dB down all_three 4 -> 4 of 5 gained 1 lost 1", out.getvalue())
            self.assertIn("0/0.80/nova/1/1/lamp/whole/whole", out.getvalue())
            self.assertNotIn("private", out.getvalue())
            self.assertNotIn("Lamp", out.getvalue())

    def test_single_and_invalid(self):
        with tempfile.TemporaryDirectory() as d, redirect_stdout(io.StringIO()) as out:
            before = sample(Path(d)/"first", 10000)
            other = sample(Path(d)/"other", 2000000, wrong_voice=True)
            compare(before)
            self.assertIn("10 dB down complete 5 of 5", out.getvalue())
            with self.assertRaisesRegex(ValueError, "distinct runs"):
                compare(before, before)
            with self.assertRaisesRegex(ValueError, "voices"):
                compare(before, other)
