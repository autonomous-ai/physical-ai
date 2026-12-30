"""Local fixtures only. No lamp, no sound output."""
import argparse, base64, io, json, math, sys, tempfile, unittest
from array import array
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lamp_pair
import long_voice
from lamp_list import cases

PLAN = cases("stories")
TIMES = {"first_ms": 420.0, "largest_step_ms": 0.0}


def tone(*parts, rate=16_000):
    """(seconds, loudness) one behind the other."""
    return array("h", [round(loud * math.sin(n / 7)) for seconds, loud in parts for n in range(int(seconds * rate))]).tobytes()


def report(change=None, heard=None, played=None):
    reads = {case["id"]: (lamp_pair.words(case["text"]), TIMES, 0.0) for case in PLAN}
    reads.update(change or {})
    with redirect_stdout(io.StringIO()) as out:
        long_voice.report(reads, heard or {}, {case["id"]: True for case in PLAN} if played is None else played)
    return next(line for line in out.getvalue().splitlines() if line.startswith("a long story"))


class LongVoice(unittest.TestCase):
    def test_the_lists(self):
        self.assertEqual(len(PLAN), 10)
        for case in PLAN:
            self.assertLessEqual(len(case["text"].encode()), 900)        # `SAY_MAX_BYTES`, os/crates/control/src/protocol.rs
            self.assertGreaterEqual(len(case["text"].split()), 120)
            self.assertNotRegex(case["text"], r"\d|[^\x20-\x7e]")
        low = json.loads(long_voice.LOW.read_text())
        self.assertEqual([case["id"] for case in low], [f"low-{n:02}" for n in range(1, 15)])
        self.assertEqual([("whisper" in case["say"][0][1].lower()) for case in low], [case["want"] == "whisper" for case in low])
        self.assertEqual(sum(case["want"] == "whisper" for case in low), 10)

    def test_the_bars_of_a_story(self):
        one, two = PLAN[0], PLAN[1]
        words = lambda case, lost=(), wrong=(): [("other" if n in wrong else word) for n, word in enumerate(lamp_pair.words(case["text"])) if n not in lost]
        judged = lambda tokens, timing=TIMES, fades=0.0, ear=None: long_voice.judged(one, tokens, timing, fades, ear)[0]
        self.assertEqual(report(), "a long story: 10 of 10, no 0, open 0: HELD")
        # Nine that were played are too few, though all of them are right; and an ear's no stands, whatever the reader had.
        self.assertEqual(report(played={case["id"]: True for case in PLAN[:9]}), "a long story: 9 of 9, no 0, open 0: too few")
        self.assertEqual(judged(words(one), ear="wrong"), "no")
        # A word here and there is the reader's; three gone in a row aren't, nor one in twenty.
        self.assertEqual(judged(words(one, wrong=(5, 50, 100))), "yes")
        self.assertEqual(judged(words(one, wrong=range(0, 120, 20))), "?")
        self.assertEqual(judged(words(one, lost=(40, 41))), "yes")
        self.assertEqual(judged(words(one, lost=(40, 41, 42))), "?")
        self.assertEqual(judged(words(one, lost=(40, 41, 42)), ear="said"), "yes")
        self.assertEqual(judged(words(one, lost=(40, 41, 42)), ear="wrong"), "no")
        # A hole, or a voice that fades, is a no whatever an ear says of the words.
        self.assertEqual(judged(words(one), dict(TIMES, largest_step_ms=100.0), ear="said"), "no")
        self.assertEqual([judged(words(one), fades=by) for by in (-3.1, -3.0, 3.0, 3.1)], ["no", "yes", "yes", "no"])
        self.assertEqual([judged([]), judged(words(one), fades=None)], ["?", "?"])
        # Nothing of one is open, and two of them are no nine of ten.
        self.assertEqual(report({one["id"]: None}), "a long story: 9 of 10, no 0, open 1: HELD")
        self.assertEqual(report({one["id"]: None, two["id"]: (words(two), TIMES, -6.0)}), "a long story: 8 of 10, no 1, open 1: open")
        self.assertEqual(report({one["id"]: (words(one), TIMES, 6.0), two["id"]: (words(two), TIMES, -6.0)}), "a long story: 8 of 10, no 2, open 0: MISSED")

    def test_it_fades(self):
        self.assertAlmostEqual(long_voice.fades_db(tone((8, 8_000))), 0, places=1)
        self.assertAlmostEqual(long_voice.fades_db(tone((6, 8_000), (2, 4_000))), -6, places=1)
        # Pauses aren't softness: half of its last quarter is still.
        self.assertAlmostEqual(long_voice.fades_db(tone((6, 8_000), (1, 0), (1, 8_000))), 0, places=1)
        self.assertIsNone(long_voice.fades_db(tone((0.3, 8_000))))
        self.assertIsNone(long_voice.fades_db(b""))

    def test_a_whisper(self):
        plan = json.loads(long_voice.LOW.read_text())
        def said(**change):
            found = {case["id"]: "yes" if case["want"] == "whisper" else "no" for case in plan}
            found.update({name.replace("_", "-"): mark for name, mark in change.items()})
            found = {name: mark for name, mark in found.items() if mark}
            with redirect_stdout(io.StringIO()) as out:
                long_voice.whispers(found)
            return out.getvalue().splitlines()
        plain = [case["id"].replace("-", "_") for case in plan if case["want"] == "aloud"]
        self.assertEqual(said(), ["a whisper: 10 of 10, no 0, open 0: HELD", "heard as one, and nobody had asked for it: 0 of 4"])
        self.assertEqual(said(low_01="no", low_03="no")[0], "a whisper: 8 of 10, no 2, open 0: MISSED")
        self.assertIn("HELD", said(**{plain[0]: "yes"})[0])
        # One whisper that couldn't be cut leaves nine: too few.
        self.assertEqual(said(**{next(case["id"] for case in plan if case["want"] == "whisper").replace("-", "_"): None})[0], "a whisper: 9 of 9, no 0, open 0: too few")
        # Who hears a whisper in everything has told us nothing.
        self.assertEqual(said(**dict.fromkeys(plain, "yes")), ["a whisper: 10 of 10, no 0, open 0: nothing is said", "heard as one, and nobody had asked for it: 4 of 4"])

    def test_the_ear(self):
        with tempfile.TemporaryDirectory() as root:
            folder, heard = Path(root), []
            for one in ("low-02", "low-01"):
                (folder / f"{one}.wav").write_bytes(b"x")
            answers = iter(["", "what", "y", "n"])
            found = long_voice.ear(folder, lambda _: next(answers), lambda clip: heard.append(clip.stem))
            self.assertEqual((found, heard), ({"low-01": "yes", "low-02": "no"}, ["low-01", "low-01", "low-02"]))
            with self.assertRaises(SystemExit):
                long_voice.ear(folder, input, print)

    def test_a_story_out_of_a_record(self):
        """The runner's folder and the bus record, as they lie on the recording Mac; the reader is a stand-in."""
        with tempfile.TemporaryDirectory() as root:
            run, bus = Path(root) / "run", Path(root) / "bus.jsonl"
            run.mkdir()
            (run / "run.json").write_text(json.dumps({"block": "stories", "lamp": "test", "build": "x"}))
            pcm = tone((4, 8_000), rate=24_000)
            start = {"id": "say-1", "at_us": 1_000_000, "took_ms": 400}
            heard = {"of": "say-1", "from": 0, "to": len(pcm) // 2, "start_us": 1_000_000, "end_us": 5_000_000, "level": 0.3, "ended": "whole"}
            row = {"id": PLAN[0]["id"], "line": "spoken", "events": {"act/progress": [start], "speaker/played": [heard]}}
            (run / "plays.jsonl").write_text(json.dumps(row) + "\n")
            put = lambda topic, raw: json.dumps({"header": {"topic": topic}, "payload_b64": base64.b64encode(raw).decode()}) + "\n"
            bus.write_text(put("act/progress", json.dumps(dict(start, status="started", kind="speech", what="say")).encode()) + put("speaker/play", json.dumps({"of": "say-1", "from": 0}).encode() + b"\n" + pcm)
                           + put("speaker/played", json.dumps(heard).encode()))
            args = argparse.Namespace(run=run, bus=bus, cli="", model="", heard=[])
            with redirect_stdout(io.StringIO()):
                results = long_voice.stories(args, lambda *_: PLAN[0]["text"])
            self.assertEqual(results, ["yes"])


if __name__ == "__main__":
    unittest.main()
