"""python3 -B -I test_silent_gaps.py"""
import base64
import gzip
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("silent_gaps.py")
spec = importlib.util.spec_from_file_location("gaps", SCRIPT)
G = importlib.util.module_from_spec(spec)
spec.loader.exec_module(G)


def status(t, seq, silent=False, answer="private", boot="same", owed=False):
    return ("voice/now", dict(seq=seq, boot=boot),
            dict(at_us=t, answers=answer, silent=silent, owed=owed))


def play(gap=700000, offset=0, other=False):
    yield "mind/decision", {}, dict(id="choice", cause="line", cause_id="private", also=["second"])
    for i in range(2):
        ask = "other" if i and other else "one"
        start = 900000 + (gap + 100000)*i
        sample = (100+offset)*i
        yield "speaker/played", {}, {"of": ask, "from": sample, "to": sample+100,
                                     "start_us": start, "end_us": start+100000, "level": .1}
        yield "act/progress", {}, dict(id=ask, cause="choice", kind="speech")


class GapTests(unittest.TestCase):
    def one(self, expected, *states):
        stats = G.count([*play(), *states])
        self.assertEqual(stats["gaps"], 1)
        self.assertEqual(stats[expected], 1, stats)

    def test_exact_boundaries(self):
        self.assertEqual(G.count(play(699999))["gaps"], 0)
        self.one("held_at_start", status(1000000, 1, True), status(1700000, 2))
        self.one("no_hold", status(900000, 1), status(1700000, 2, True))

    def test_hold_before_and_during(self):
        self.one("held_at_start", status(900000, 1, True), status(1400000, 2, True), status(1600000, 3))
        self.one("held_later", status(900000, 1), status(1300000, 2, True), status(1500000, 3))
        self.one("no_hold", status(900000, 1, True), status(1000000, 2), status(1700000, 3))

    def test_answer_identity(self):
        self.one("unknown", status(900000, 1), status(1200000, 2, True, "unrelated"), status(1800000, 3))
        self.one("held_at_start", status(900000, 1, True, "second"), status(1690000, 2))
        self.one("unknown", status(900000, 1, owed=True), status(1800000, 2))

    def test_coverage(self):
        self.one("unknown")
        self.one("unknown", status(900000, 1))
        self.one("unknown", status(900000, 1), status(1800000, 3))
        self.one("unknown", status(900000, 1), status(1800000, 2, boot="different"))
        self.one("unknown", status(900000, 1, True), status(4100000, 2))
        self.one("no_hold", status(900000, 1), status(1300000, 2), status(1800000, 3))

    def test_incomplete_or_nonanswer(self):
        records = list(play())
        self.assertEqual(G.count(records[1:])["unlinked_gaps"], 1)
        records[0][2]["cause"] = "moment"
        self.assertEqual(G.count(records)["other_gaps"], 1)
        self.assertEqual(G.count(records)["gaps"], 0)

    def test_different_asks_and_missing_samples(self):
        self.assertEqual(G.count(play(offset=1))["missing_samples"], 1)
        self.assertEqual(G.count(play(offset=1))["gaps"], 0)
        self.assertEqual(G.count(play(other=True))["gaps"], 0)
        self.assertEqual(G.count(play(other=True))["answers"], 1)

    def test_quiet_samples_are_still_playback(self):
        records = list(play(offset=100))
        records.append(("speaker/played", {}, {"of":"one", "from":100, "to":200,
                                               "start_us":1000000, "end_us":1700000, "level":0}))
        self.assertEqual(G.count(records)["gaps"], 0)

    def test_only_counts_leave_the_recorder(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp) / "lamp"
            folder.mkdir()
            for topic, header, body in [*play(), status(900000, 1), status(1800000, 2)]:
                with gzip.open(folder/(topic.replace("/", "_")+".jsonl.gz"), "at") as f:
                    encoded = base64.b64encode(json.dumps(dict(body, words="secret")).encode()).decode()
                    print(json.dumps(dict(header=dict(header, topic=topic), payload_b64=encoded)), file=f)
            out = subprocess.check_output([sys.executable, "-I", "-B", str(SCRIPT), temp], text=True)
            self.assertIn("answers=1 matched=1 interrupted=1", out)
            self.assertIn("gaps=1 held_at_start=0 held_later=0 no_hold=1 unknown=0", out)
            self.assertTrue(all(part.split("=")[-1].isdigit() for part in out.split()))
            for private in ("private", "secret", "choice", "second", temp):
                self.assertNotIn(private, out)


if __name__ == "__main__":
    unittest.main()
