#!/usr/bin/env python3
"""score.py's tests: python3 -B os/tools/living-score/score-test.py"""
import base64
import importlib.util
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("score", HERE / "score.py")
score = importlib.util.module_from_spec(spec)
spec.loader.exec_module(score)


def says(name):
    return json.dumps({"feeling": name, "why": "it moved"})


class Score(unittest.TestCase):
    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)

    def clip(self, name):
        (self.dir / "clips" / name).mkdir(parents=True)
        (self.dir / "clips" / name / "strip.jpg").write_bytes(b"picture of " + name.encode())

    def test_every_feeling_at_every_strength_in_an_order_that_changes(self):
        one, two = score.plan("a"), score.plan("b")
        self.assertEqual(len(one), 13 * 3 + 3)
        self.assertEqual(len({(r["feeling"], r["strength"]) for r in one}), 13 * 3 + 1)
        self.assertNotEqual([r["feeling"] for r in one], [r["feeling"] for r in two])

    def test_the_judge_is_told_nothing_of_what_was_asked(self):
        self.clip("c01")
        (self.dir / "cleared.txt").write_text("c01\n")
        score.write(self.dir, "key.json", [{"clip": "c01", "feeling": "sad", "strength": "medium"}])
        sent = []
        score.judge(self.dir, lambda body: sent.append(body) or says("sad"), "m", 10)
        self.assertEqual(len(sent), 3)
        for body in sent:
            text, picture = body["messages"][0]["content"]
            self.assertTrue(all(name in text["text"] for name in score.FEELINGS))
            self.assertNotIn("medium", text["text"])
            self.assertNotIn("c01", json.dumps(body))
        self.assertGreater(len({b["messages"][0]["content"][0]["text"] for b in sent}), 1, "the names keep one order")

    def test_only_a_cleared_clip_is_sent(self):
        self.clip("c01")
        self.clip("c02")
        sent = []
        score.judge(self.dir, lambda body: sent.append(body) or says("sad"), "m", 10)
        self.assertEqual(sent, [], "nothing was cleared")
        (self.dir / "cleared.txt").write_text("c02\n")
        self.assertEqual(list(score.judge(self.dir, lambda body: says("sad"), "m", 10)), ["c02"])

    def test_a_judge_cut_short_goes_on_where_it_was(self):
        self.clip("c01")
        (self.dir / "cleared.txt").write_text("c01")
        calls = []

        def fails_second(body):
            calls.append(1)
            if len(calls) == 2:
                raise RuntimeError("no answer")
            return says("sad")
        with self.assertRaises(RuntimeError):
            score.judge(self.dir, fails_second, "m", 10)
        score.judge(self.dir, fails_second, "m", 10)
        self.assertEqual(len(calls), 4)

    def test_what_a_reply_names(self):
        self.assertEqual(score.answer("```json\n" + says("Sad") + "\n```"), "sad")
        self.assertEqual(score.answer(says("can't tell")), "can't tell")
        for reply in ("", None, "sad", says("melancholy"), "{broken", '{"mood": "sad"}'):
            self.assertIsNone(score.answer(reply), reply)

    def test_two_of_three_decide(self):
        tries = lambda *names: [{"feeling": n} for n in names]
        self.assertEqual(score.verdict(tries("sad", "shy", "sad")), "sad")
        self.assertIsNone(score.verdict(tries("sad", "shy", "bored")))
        self.assertIsNone(score.verdict(tries(None, None, "sad")))

    def test_the_table_counts_medium_and_big_and_says_what_is_missing(self):
        key = [{"clip": "c1", "feeling": "sad", "strength": "big"}, {"clip": "c2", "feeling": "shy", "strength": "medium"},
               {"clip": "c3", "feeling": "sad", "strength": "small"}, {"clip": "c4", "feeling": "nothing", "strength": "none"},
               {"clip": "c5", "feeling": "proud", "strength": "big"}]
        said = {c: [{"feeling": n}] * 3 for c, n in (("c1", "sad"), ("c2", "sad"), ("c3", "sad"), ("c4", "bored"))}
        text = score.table(key, said, "abc", "m")
        self.assertIn("1 of 2 named right at medium and big (5.0 of 10", text)
        self.assertIn("| shy | not judged | sad | not judged |", text)
        self.assertIn("(1 clips) the judge named a feeling in 1.", text)
        self.assertIn("**Not judged:** 1 of 5", text)
        self.assertIn("no clip at medium or big was judged", score.table(key, {}, "abc", "m"))

    def test_a_value_is_never_a_word_of_the_shells(self):
        self.assertEqual(score.command("ask {feeling} --at '{strength}'", feeling="a b; rm", strength="big"),
                         ["ask", "a b; rm", "--at", "big"])

    def test_the_frames_are_spread_over_the_whole_clip(self):
        picked = score.chosen(list(range(100)))
        self.assertEqual((len(picked), picked[0], picked[-1]), (12, 0, 99))
        self.assertEqual(score.chosen([1, 2]), [1, 2])

    def test_a_clip_whose_ask_or_camera_failed_is_filmed_again(self):
        score.write(self.dir, "key.json", [{"clip": "c01", "feeling": "sad", "strength": "big"}])
        camera = f"{sys.executable} -c \"import sys;open(sys.argv[1]+'/frame-000.jpg','w');sys.exit(%d)\" {{out}}"
        ask = f"{sys.executable} -c \"import sys;sys.exit(%d)\""
        for camera_ends, ask_ends in ((0, 3), (4, 0)):
            with self.assertRaisesRegex(SystemExit, "c01: not kept"):
                score.film(self.dir, camera % camera_ends, ask % ask_ends, 0, 0)
            self.assertFalse((self.dir / "clips" / "c01").exists())
        self.assertEqual(score.sheets(self.dir), [], "a clip not kept has no strip")
        with self.assertRaisesRegex(SystemExit, "not settled"):
            score.film(self.dir, camera % 0, ask % 0, 0, 0, settle_with=ask % 1)
        score.film(self.dir, camera % 0, ask % 0, 0, 0, settle_with=ask % 0)
        self.assertEqual([p.name for p in (self.dir / "clips").iterdir()], ["c01"])

    def test_a_clip_whose_feeling_was_replaced_is_thrown_out(self):
        felt = lambda kind, step="s1": {"kind": kind, "step": step}
        sad, own = felt("sad"), felt("happy", "s2")
        for rows, feeling, why in (
                ([(0, None), (2, sad), (9, sad), (99, None)], "sad", None),
                ([(0, None), (2, sad), (5, None), (99, None)], "sad", "ended before"),
                ([(0, own), (2, None), (4, sad), (99, None)], "sad", None),
                ([(0, own), (2, own), (3, sad), (99, sad)], "sad", None),
                ([(0, None), (2, sad), (5, own), (99, None)], "sad", "replaced"),
                ([(0, None), (2, sad), (5, felt("sad", "s2")), (99, None)], "sad", "replaced"),
                ([(0, None), (2, own), (5, sad), (99, None)], "sad", "came first"),
                ([(0, None), (99, None)], "sad", "never"),
                ([(0, None), (99, None)], score.NOTHING, None),
                ([(0, own), (99, None)], score.NOTHING, "felt something"),
                ([(0, None), (4, own), (99, None)], score.NOTHING, "felt something"),
                ([(0, None), (2, sad)], "sad", "doesn't cover"),
                ([(5, sad), (99, None)], "sad", "doesn't cover")):
            said = score.spoiled(rows, feeling, 1, 10)
            self.assertTrue(said is None if why is None else said and why in said, (rows, feeling, said))

    def test_held_reads_a_recording_and_film_takes_the_clip_again(self):
        score.write(self.dir, "key.json", [{"clip": "c01", "feeling": "sad", "strength": "big"},
                                           {"clip": "c02", "feeling": "sad", "strength": "small"}])
        camera = f"{sys.executable} -c \"import sys;open(sys.argv[1]+'/frame-000.jpg','w')\" {{out}}"
        score.film(self.dir, camera, f"{sys.executable} -c pass", 0, 0)
        times = score.read(self.dir, "times.json")
        self.assertEqual(sorted(times), ["c01", "c02"])
        (a, b), (c, d) = times["c01"], times["c02"]
        lines = [json.dumps({"n": 1, "topic": "expression/state"})]  # the topic's own declaration carries no value
        for at, kind in ((a - 5, None), (a + 1, "sad"), (b + 1, None), (c + 1, "happy"), (d + 9, None)):
            told = {"felt": {"kind": kind, "step": f"s{at}"}} if kind else {}
            lines.append(json.dumps({"header": {"topic": "expression/state", "at_unix_ms": at + 700},
                                     "payload_b64": base64.b64encode(json.dumps({"mood": told}).encode()).decode()}))
        bus = self.dir / "bus.jsonl"
        bus.write_text("\n".join(lines) + "\n")
        self.assertEqual(score.held(self.dir, bus, 700), {"c02": "it never felt it"})
        self.assertTrue((self.dir / "clips" / "c01").exists())
        self.assertFalse((self.dir / "clips" / "c02").exists(), "so `film` takes it again")

    def test_a_folder_with_no_film_says_so(self):
        (self.dir / "clips" / "c01").mkdir(parents=True)
        with self.assertRaisesRegex(SystemExit, "no film"):
            score.main(["sheet", str(self.dir)])

    @unittest.skipUnless(shutil.which("ffmpeg"), "needs ffmpeg")
    def test_film_sheet_and_table_run_whole(self):
        maker = self.dir / "camera.py"
        maker.write_text("import subprocess,sys\nsubprocess.run(['ffmpeg','-v','error','-f','lavfi','-i',"
                         "'testsrc=size=64x96:rate=3:duration=5',sys.argv[1]+'/frame-%03d.jpg'],check=True)\n")
        asks = self.dir / "asks.txt"
        asker = self.dir / "ask.py"
        asker.write_text(f"import sys\nopen({str(asks)!r},'a').write(' '.join(sys.argv[1:])+'\\n')\n")
        run = self.dir / "run"
        self.assertEqual(score.main(["plan", str(run), "--seed", "1", "--strengths", "big"]), 0)
        clips = [r["clip"] for r in score.read(run, "key.json")][:4]
        score.main(["film", str(run), "--film", f"{sys.executable} {maker} {{out}}", "--lead", "0", "--rest", "0",
                    "--ask", f"{sys.executable} {asker} {{feeling}} {{strength}}", "--only", *clips])
        self.assertEqual(len(score.sheets(run)), 4)
        self.assertTrue((run / "all.jpg").exists())
        key = {r["clip"]: r for r in score.read(run, "key.json")}
        self.assertEqual(asks.read_text().split("\n")[:-1],
                         [f"{key[c]['feeling']} big" for c in clips if key[c]["feeling"] != "nothing"])


if __name__ == "__main__":
    unittest.main()
