"""python3 -B -I test_own_sound.py"""
import base64, contextlib, importlib.util, io, json, math, tempfile, unittest, wave
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


O, F = load("own_sound"), load("feeling_listen")
tone = lambda hertz, seconds, rate=24_000: b"".join(round(9_000 * math.sin(2 * math.pi * hertz * n / rate)).to_bytes(2, "little", signed=True) for n in range(int(seconds * rate)))


def level(pcm):
    samples = memoryview(pcm).cast("h")[200:-200]
    return math.sqrt(sum(one * one for one in samples) / len(samples))


def record(run, which, skip=(), lost=(), twice=(), heard=2400, nowhere=(), how="whole", last=True):
    """Ten cases, 10 s apart; each answer is two asks of 0.1 s, the second told first in the file."""
    with (run / "cases.jsonl").open("w") as cases, (run / "bus.jsonl").open("w") as bus, (run / "sound.jsonl").open("w") as sound:
        for n in range(1, 11):
            at = 1_798_000_000_000 + 10_000 * n
            print(json.dumps({"id": f"{which}-{n:02}", "said": [{"from": at - 1500, "to": at - 500, "words": "secret"}]}), file=cases)
            for extra in range(0 if n in skip else 2 if n in twice else 1):
                name, start = f"d-{n}-{extra}", (10_000 * n + 2_000 * extra) * 1000
                put = lambda topic, **body: print(json.dumps({"t": topic, "at": at + 2_000 * extra, "b": body}), file=bus)
                put("mind/decision", id=name, cause="line", cause_id=f"l-{n}")
                for part in (2, 1):
                    of, since = f"{name}-s{part}", start + part * 300_000
                    put("act/progress", id=of, cause=name, kind="speech", status="started", at_us=since)
                    if n in nowhere:         # the last stretch told by itself, and the end behind it with no place of its own
                        put("speaker/played", of=of, start_us=since, end_us=since + 100_000, level=0.3, to=heard, **{"from": 0})
                        put("speaker/played", of=of, start_us=since + 100_000, end_us=since + 100_000, level=0, to=0, ended=how, **{"from": 0})
                    else:
                        put("speaker/played", of=of, start_us=since, end_us=since + 100_000, level=0.3, to=heard, ended="whole", **{"from": 0})
                    if last:                 # an empty block may be the last
                        print(json.dumps({"header": {"topic": "speaker/play", "boot": "x", "at_us": since},
                                          "payload_b64": base64.b64encode(json.dumps({"of": of, "from": 2400, "last": True}).encode() + b"\n").decode()}), file=sound)
                    for block in range(5):
                        if n in lost and block == 2:
                            continue
                        head = json.dumps({"of": of, "from": 480 * block}).encode() + b"\n" + bytes([part, 0]) * 480
                        print(json.dumps({"header": {"topic": "speaker/play", "boot": "x", "at_us": since}, "payload_b64": base64.b64encode(head).decode()}), file=sound)


class Own(unittest.TestCase):
    def cut(self, which, **more):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()) as out:
            run = Path(tmp) / "run"
            run.mkdir()
            record(run, which, **more)
            O.main(run, Path(tmp) / "clips", which)
            clips = {}
            for path in sorted((Path(tmp) / "clips").iterdir()):
                with wave.open(str(path)) as file:
                    clips[path.stem] = (file.getframerate(), file.readframes(file.getnframes()))
        self.assertNotIn("secret", out.getvalue())
        return clips, out.getvalue()

    def test_each_answer_is_whole_and_in_order(self):
        clips, out = self.cut("feeling")
        self.assertEqual(list(clips), F.IDS)
        self.assertEqual(clips["feeling-03"], (24_000, b"\1\0" * 2400 + b"\2\0" * 2400))
        self.assertIn("10 of 10", out)
        # Somebody cut it off at half of each: only what sounded.
        self.assertEqual(self.cut("feeling", heard=1200)[0]["feeling-03"][1], b"\1\0" * 1200 + b"\2\0" * 1200)

    def test_an_end_that_says_no_place(self):
        """`pai-sound` tells it 0 to 0 where the last stretch was told just before (Rebrand, 30 December): whole is all of it, also where that stretch is lost."""
        for heard in (2400, 960):
            clips, out = self.cut("feeling", nowhere=(3, 7), heard=heard)
            self.assertEqual(clips["feeling-03"][1], b"\1\0" * 2400 + b"\2\0" * 2400)
            self.assertIn("10 of 10", out)
        # A block missing, or nothing that says how long it is: that case is open. A drop with no place is never made longer.
        for more, why in ((dict(lost=(3,)), "a block lost"), (dict(last=False), "how long isn't told"), (dict(how="dropped"), "playback unconfirmed")):
            clips, out = self.cut("feeling", nowhere=(3,), **more)
            self.assertNotIn("feeling-03", clips)
            self.assertIn("feeling-03: ? ", out)
            self.assertIn(why, out)
            self.assertIn("9 of 10", out)

    def test_the_rehearsal_over_any_record(self):
        def rehearse(**more):
            with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()) as out:
                record(Path(tmp), "feeling", **more)
                (Path(tmp) / "cases.jsonl").unlink()
                before = sorted(Path(tmp).iterdir())
                says = O.rehearse(tmp)
                self.assertEqual(sorted(Path(tmp).iterdir()), before, "nothing is kept")
            return says, out.getvalue()
        says, out = rehearse()
        self.assertEqual(says, "IT CAN BE CUT")
        self.assertIn("things that sounded and ended: 20; their sound whole 20, a block lost 0, none of it there 0", out)
        self.assertIn("the first 5 are 0.5 s, at 16 kHz 0.5 s; loudest sample 2", out)
        self.assertIn("told whole with no place of their own: 0,", out)
        says, out = rehearse(nowhere=range(1, 11))
        self.assertEqual(says, "IT CAN BE CUT")
        self.assertIn("told whole with no place of their own: 20, of these how long isn't told: 0", out)
        self.assertTrue(rehearse(nowhere=range(1, 11), last=False)[0].startswith("NOT LIKE THIS"))
        says, out = rehearse(lost=(1, 2, 3))
        self.assertTrue(says.startswith("NOT LIKE THIS"))
        self.assertIn("a block lost 6", out)

    def test_one_bad_case_costs_that_case_alone(self):
        clips, out = self.cut("feeling", skip=(2,), lost=(5,), twice=(7,))
        self.assertEqual(sorted(set(F.IDS) - set(clips)), ["feeling-02", "feeling-05", "feeling-07"])
        for line in ("feeling-02: ? no answer", "feeling-05: ? a block lost", "feeling-07: ? two answers", "7 of 10"):
            self.assertIn(line, out)

    def test_each_started_part_needs_a_known_end(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            record(run, "feeling")
            path = run / "bus.jsonl"
            rows = [json.loads(line) for line in path.read_text().splitlines()]
            with path.open("w") as bus:
                for row in rows:
                    part = row["b"]
                    if row["t"] == "speaker/played":
                        if part["of"] == "d-2-0-s2":
                            continue  # started, but the entire playback report is missing
                        if part["of"] == "d-3-0-s2":
                            del part["ended"]
                        if part["of"] == "d-4-0-s2":
                            part["ended"] = "failed"
                        if part["of"] == "d-5-0-s2":
                            # A separate end marker tells how much sounded, even if we lost a report.
                            part.update(to=480, end_us=part["start_us"] + 20_000)
                            del part["ended"]
                            print(json.dumps(row), file=bus)
                            part.update(ended="dropped", start_us=part["start_us"] + 50_000)
                            part.update({"from": 1200, "to": 1200, "end_us": part["start_us"]})
                    print(json.dumps(row), file=bus)
            cuts = O.answers(run, F.IDS)
            self.assertEqual([name for name, pcm, _ in cuts if pcm is None], F.IDS[1:4])
            self.assertEqual(cuts[4][1], b"\1\0" * 2400 + b"\2\0" * 1200)

    def test_timing_stays_with_each_clip(self):
        timing = load("tongue_time")
        for which in ("tongue", "feeling"):
            with self.subTest(which=which), tempfile.TemporaryDirectory() as tmp:
                run = Path(tmp)
                record(run, which, skip=(2,), twice=(7, 8))
                path = run / "bus.jsonl"
                rows = [json.loads(line) for line in path.read_text().splitlines()]
                with path.open("w") as bus:
                    for row in rows:
                        b = row["b"]
                        if row["t"] == "act/progress":
                            b["took_ms"] = 1001 if b["id"] == "d-9-0-s1" else 1000
                        if row["t"] == "speaker/played":
                            if b["of"] == "d-4-0-s2":
                                b["ended"] = "dropped"
                            # Lose one part of answer 6 and the entire second answer to question 8.
                            if b["of"] == "d-6-0-s2" or b["of"].startswith("d-8-1-"):
                                continue
                        print(json.dumps(row), file=bus)
                ids = [f"{which}-{n:02}" for n in range(1, 11)]
                cuts = O.answers(run, ids)
                self.assertEqual([name for name, pcm, _ in cuts if pcm is None], [ids[i] for i in (1, 5, 6, 7)])
                (run / "sound.jsonl").unlink()  # timing also works on a record without audio
                with contextlib.redirect_stdout(io.StringIO()) as out:
                    timing.timing(run, which)
                marks = "yes ? yes no yes ? ? ? no yes".split()
                self.assertEqual(out.getvalue().splitlines(), [f"{case} {mark}" for case, mark in zip(ids, marks)])

    def test_the_reader_of_languages_takes_them(self):
        clips, _ = self.cut("tongue")
        self.assertEqual({(rate, len(pcm)) for rate, pcm in clips.values()}, {(16_000, 6400)})

    def test_the_other_rate_keeps_the_voice_and_lets_nothing_fold_back(self):
        for hertz in (200, 1_000, 3_000, 6_000):
            self.assertAlmostEqual(level(O.to_16k(tone(hertz, 0.2))) / level(tone(hertz, 0.2)), 1, delta=0.05)
        self.assertLess(level(O.to_16k(tone(10_000, 0.2))), 0.02 * level(tone(10_000, 0.2)))

    def test_without_the_topic_it_says_so(self):
        with tempfile.TemporaryDirectory() as tmp:
            record(Path(tmp), "tongue")
            (Path(tmp) / "sound.jsonl").unlink()
            with self.assertRaises(SystemExit):
                O.main(tmp, Path(tmp) / "clips", "tongue")


if __name__ == "__main__":
    unittest.main()
