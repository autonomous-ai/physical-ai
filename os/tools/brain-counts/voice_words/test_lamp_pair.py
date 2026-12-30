"""Local, invented D22 recordings. No lamp or speech service."""
import base64
import gzip
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lamp_pair as pair
from lamp_list import cases

TIME = {"first_ms": 200, "largest_step_ms": 0}


def fixture(folder, key, *, omit="", end="whole", conflict=False):
    folder.mkdir()
    (folder / "run.json").write_text(json.dumps(dict(block="core", lamp="test", build="abc")))
    act = dict(id=key, at_us=1_000_000, took_ms=200)
    row = dict(id="01", line="spoken", events={"act/progress": [act], "speaker/played": []})
    (folder / "plays.jsonl").write_text(json.dumps(row))
    bus = folder / "bus.jsonl.gz"
    with gzip.open(bus, "wt") as stream:
        def put(topic, body, pcm=None):
            payload = json.dumps(body).encode() + (b"\n" + pcm if pcm else b"")
            if topic != omit:
                print(json.dumps(dict(header=dict(topic=topic),
                                      payload_b64=base64.b64encode(payload).decode())), file=stream)
        put("act/progress", dict(act, kind="speech", what="say", status="started"))
        for n in (1, 0):
            pos = {"of": key, "from": n * 480}
            put("speaker/play", pos, b"\1\0" * 480)
            if conflict:
                put("speaker/play", pos, b"\2\0" * 480)
        for n in range(2):
            start = act["at_us"] + n * 25_000
            put("speaker/played", {"of": key, "from": n * 480, "to": (n + 1) * 480,
                                    "level": .4, "start_us": start, "end_us": start + 20_000})
        put("speaker/played", {"of": key, "from": 960, "to": 960, "level": 0,
                               "start_us": 1_045_000, "end_us": 1_045_000, "ended": end})
    return [row], bus


class Pair(unittest.TestCase):
    def test_times_and_numbers(self):
        for a, b in [("7:15", "seven fifteen"), ("8:05", "eight oh five"),
                     ("6:00", "six o'clock"), ("58%", "fifty-eight percent"),
                     ("$42.50", "forty two dollars and fifty cents"),
                     ("105", "one hundred and five")]:
            self.assertEqual(pair.words(a), pair.words(b))

    def test_edits(self):
        self.assertEqual(pair.edits(["a", "b"], ["b"]), (1, {0}))
        self.assertEqual(pair.edits(["a", "b"], ["a", "c"]), (1, set()))
        self.assertEqual(pair.edits(["a"], ["a", "a"]), (1, set()))

    def test_bars_and_id_matching(self):
        baseline = {r["id"]: (pair.words(r["text"]), TIME) for r in cases("core")}
        def run(left, right=baseline, verified=True, heard=None):
            with redirect_stdout(StringIO()) as log:
                result = pair.report(left, right, verified, heard)
            self.assertNotIn("private", log.getvalue())
            return result
        p = dict(reversed(list(baseline.items())))
        self.assertEqual(run(p), "held")
        self.assertEqual(run(p, verified=False), "incomplete")
        p["57"] = (["private"], TIME)
        self.assertEqual(run(p), "held")
        # A word the reader has less with Phonon alone waits for an ear, and the ear says which it was.
        p["01"] = (baseline["01"][0][:-1], TIME)
        self.assertEqual(run(p), "open")
        self.assertEqual(run(p, heard={"02": "said"}), "open")
        self.assertEqual(run(p, heard={"01": "said"}), "held")
        self.assertEqual(run(p, heard={"01": "missing"}), "missed")
        self.assertEqual(run(p, dict(p)), "held")
        # Three more of 367 hold. Four in one line are one toss, and say nothing.
        p["01"] = (baseline["01"][0] + ["private"] * 3, TIME)
        self.assertEqual(run(p), "held")
        p["01"][0].append("private")
        self.assertEqual(run(p), "not to be said")
        # One more in each of six lines, and never the other way round, is no chance.
        many = dict(baseline)
        for one in ("01", "02", "03", "04", "05", "06"):
            many[one] = (baseline[one][0] + ["private"], TIME)
        self.assertEqual(run(many), "missed")
        # And as many lines on the usual voice's side make it even.
        self.assertEqual(run(many, many), "held")
        # Four of forty may be lost, not five.
        for one in ("01", "02", "03", "04"):
            del p[one]
        self.assertEqual(run(p), "held")
        del p["05"]
        self.assertEqual(run(p), "incomplete")

    def test_exact_swaps_close_to_the_one_in_twenty_bar(self):
        # 12 unequal pairs. 198 of the 4,096 assignments give a difference of eight or more.
        pairs = [(1, 0)] * 9 + [(0, 1), (2, 0), (0, 2)] + [(0, 0)] * 28
        self.assertEqual(pair.by_chance(pairs), 198 / 4096)
        self.assertEqual(pair.judged(pairs[::-1], 367, [], {}), ("missed", "held", "missed"))
        self.assertEqual(pair.by_chance([(1, 1)] * 40), 1)

    def test_an_ear_cannot_overwrite_a_missing_word(self):
        base = ["lamp_pair.py", "--phonon", "p", "--usual", "u", "--model", "m",
                "--phonon-bus", "a", "--usual-bus", "b", "--heard", "14=missing"]
        for tail in (["14=said"], ["--heard", "14=said"]):
            with patch.object(sys, "argv", base + tail), patch.object(pair, "load_run") as load:
                with self.assertRaisesRegex(ValueError, "Duplicate"):
                    pair.main()
                load.assert_not_called()

    def test_missing_evidence(self):
        for opts in [dict(omit=t) for t in ("act/progress", "speaker/play", "speaker/played")] + [
                dict(end="failed"), dict(end="dropped"), dict(conflict=True)]:
            with self.subTest(opts=opts), tempfile.TemporaryDirectory() as tmp:
                rows, bus = fixture(Path(tmp) / "run", "source", **opts)
                self.assertEqual(list(pair.clips(rows, bus)), [])

    def test_join_requires_the_exact_start(self):
        with tempfile.TemporaryDirectory() as tmp:
            rows, bus = fixture(Path(tmp) / "run", "source")
            [(i, key, pcm, timing)] = pair.clips(rows, bus)
            self.assertEqual((i, key, len(pcm)), ("01", ("source", 1_000_000), 1280))
            self.assertEqual(timing, dict(first_ms=200, largest_step_ms=5))
            self.assertEqual(list(pair.clips(rows * 2, bus)), [])
            rows[0]["events"]["act/progress"][0]["at_us"] += 1
            self.assertEqual(list(pair.clips(rows, bus)), [])

    def test_a_lost_report_of_what_was_played_costs_no_words(self):
        """The middle one of three pieces was played and its message lost: the clip is whole, and there was no gap. A piece of the sound lost is still no clip."""
        def capture(folder, *, played=(0, 1, 2), given=(0, 1, 2), end=1440, last=True):
            [row], _ = fixture(folder, "source")
            bus = folder / "three.jsonl"
            with bus.open("w") as stream:
                def put(topic, body, pcm=b""):
                    payload = json.dumps(body).encode() + (b"\n" + pcm if pcm else b"")
                    print(json.dumps(dict(header=dict(topic=topic), payload_b64=base64.b64encode(payload).decode())), file=stream)
                put("act/progress", dict(id="source", at_us=1_000_000, took_ms=200, kind="speech", what="say", status="started"))
                for n in given:
                    put("speaker/play", {"of": "source", "from": n * 480, "last": last and n == 2}, bytes([n + 1, 0]) * 480)
                for n in played:
                    start = 1_000_000 + n * 20_000
                    put("speaker/played", {"of": "source", "from": n * 480, "to": (n + 1) * 480, "level": .4, "start_us": start, "end_us": start + 20_000})
                put("speaker/played", {"of": "source", "from": end, "to": end, "level": 0, "start_us": 1_060_000, "end_us": 1_060_000, "ended": "whole"})
            return list(pair.clips([row], bus))

        with tempfile.TemporaryDirectory() as tmp:
            [whole] = capture(Path(tmp) / "whole")
            [hole] = capture(Path(tmp) / "hole", played=(0, 2))
            self.assertEqual(hole, whole)
            self.assertEqual(hole[3]["largest_step_ms"], 0)
            self.assertEqual(capture(Path(tmp) / "lost", given=(0, 2)), [])
            # The end with no place of its own: all of it, where its length is told, and else no clip.
            self.assertEqual(capture(Path(tmp) / "nowhere", end=0), [whole])
            self.assertEqual(capture(Path(tmp) / "nor how long", end=0, last=False), [])

    def test_both_complete_blocks_from_gzipped_bus_to_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            cmd = ["lamp_pair.py", "--verified-pair", "--model", "model"]
            responses = []
            for side in ("phonon", "usual"):
                folder = Path(tmp) / side
                folder.mkdir()
                cmd.extend(["--" + side, str(folder), "--" + side + "-bus", str(folder)])
                plays = []
                for case in cases("core"):
                    prompt = case["id"]
                    rows, bus = fixture(folder / prompt, side + prompt)
                    plays.append(json.dumps(dict(rows[0], id=prompt)))
                    (folder / "run.json").write_bytes((bus.parent / "run.json").read_bytes())
                    responses.append(case["text"])
                (folder / "plays.jsonl").write_text("\n".join(plays))
            with patch.object(sys, "argv", cmd), redirect_stdout(StringIO()) as log:
                with patch.object(pair.audio.R, "listen", side_effect=responses) as reader:
                    pair.main()
            self.assertEqual(reader.call_count, 100)
            printed = log.getvalue()
            self.assertIn("English pairs=40 words=367 errors=0/0", printed)
            self.assertIn("German pairs=5", printed)
            self.assertIn("Vietnamese pairs=5", printed)
            self.assertIn("English paired reader held", printed)
            for text in responses:
                self.assertNotIn(text, printed)

    def test_cli_is_blind_and_does_not_print_the_words(self):
        with tempfile.TemporaryDirectory() as tmp:
            cmd = ["lamp_pair.py", "--model", "model", "--cli", "reader"]
            for side in ("phonon", "usual"):
                path = Path(tmp) / side
                _, bus = fixture(path, "private-" + side)
                cmd.extend(["--" + side, str(path), "--" + side + "-bus", str(bus)])

            def listen(pcm, lang, cli, model):
                self.assertNotIn("lamp_list", sys.modules)
                self.assertEqual((lang, cli, model), ("en", "reader", Path("model")))
                return "private"

            with patch.object(sys, "argv", cmd), patch.dict(sys.modules), redirect_stdout(StringIO()) as log:
                del sys.modules["lamp_list"]
                with patch.object(pair.audio.R, "listen", side_effect=listen) as reader:
                    pair.main()
                self.assertEqual(reader.call_count, 2)
                self.assertIn("English pairs=1", log.getvalue())
                self.assertIn("English paired reader incomplete", log.getvalue())
                self.assertNotIn("private", log.getvalue())
                with patch.object(sys, "argv", cmd + ["--usual-bus", cmd[8]]):
                    with self.assertRaises(ValueError):
                        pair.main()


if __name__ == "__main__":
    unittest.main()
