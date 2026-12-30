"""python3 -B -I test_felt_or_plain.py: made-up tones alone."""
import array, importlib.util, json, math, shutil, subprocess, sys, tempfile, unittest, wave
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("felt_or_plain", HERE / "felt_or_plain.py")
F = importlib.util.module_from_spec(spec)
spec.loader.exec_module(F)
CASES = json.loads((HERE / "feeling10.json").read_text())


def tone(path, loud, seconds, pause=0.0, rate=24_000):
    pcm = array.array("h", (int(loud * math.sin(n * 0.05)) for n in range(int(seconds * rate))))
    pcm.extend([0] * int(pause * rate))
    if sys.byteorder == "big":
        pcm.byteswap()
    with wave.open(str(path), "wb") as file:
        file.setparams((1, 2, rate, 0, "NONE", ""))
        file.writeframes(pcm.tobytes())


class Felt(unittest.TestCase):
    def ten(self, folder, felt=lambda want: (1.0, 1.0), chance=1.0, leave_out=()):
        folders = [Path(folder) / name for name in ("felt", "plain", "again")]
        for one in folders:
            one.mkdir()
        for case in CASES:
            loud, slow = felt(case["want"])
            if case["id"] not in leave_out:
                tone(folders[0] / f"{case['id']}.wav", 4_000 * loud, 0.5 * slow)
            tone(folders[1] / f"{case['id']}.wav", 4_000, 0.5, pause=0.3)
            tone(folders[2] / f"{case['id']}.wav", 4_000 * chance, 0.5)
        return folders

    def says(self, what, *folders):
        done = subprocess.run([sys.executable, "-B", "-I", str(HERE / "felt_or_plain.py"), what, *map(str, folders)], capture_output=True, text=True)
        return done.stdout + done.stderr

    acted = staticmethod(lambda want: (1.6, 0.9) if F.WAYS[want] == "lively" else (0.7, 1.2))

    def test_up_and_down_as_it_should(self):
        with tempfile.TemporaryDirectory() as folder:
            three = self.ten(folder, self.acted)
            self.assertIn("goes the way it should: 10 of 10", self.says("score", *three))
            self.assertIn("it can judge", self.says("level", three[0]))
            # Who judges doesn't see what was wanted.
            told = self.says("judge", *three)
            self.assertFalse([word for word in F.WAYS if word in told], told)

    def test_the_wrong_way_is_no_yes(self):
        with tempfile.TemporaryDirectory() as folder:
            turned = lambda want: self.acted("calm" if F.WAYS[want] == "lively" else "glad")
            self.assertIn("goes the way it should: 0 of 10; not to be judged 0", self.says("score", *self.ten(folder, turned)))

    def test_all_the_same_is_never_quiet(self):
        with tempfile.TemporaryDirectory() as folder:
            # Two are far apart, so that it judges at all; the other eight are as plain as the plain ones.
            some = iter([(2.0, 1.0), (0.5, 1.0)])
            told = self.says("score", *self.ten(folder, lambda want: next(some, (1.0, 1.0))))
            self.assertIn("not to be judged 8", told)

    def test_no_more_than_chance_is_none(self):
        with tempfile.TemporaryDirectory() as folder:
            # The plain ones differ from each other by as much as the acted ones from them.
            self.assertIn("goes the way it should: 0 of 10; not to be judged 10", self.says("score", *self.ten(folder, self.acted, chance=2.6)))

    def test_a_voice_levelled_out_is_not_judged(self):
        with tempfile.TemporaryDirectory() as folder:
            told = self.says("score", *self.ten(folder, lambda want: (1.0, 1.4)))
            self.assertIn("it judges nothing", told)
            self.assertNotIn("of 10;", told.replace("10 of 10 measured", ""))

    def test_one_that_is_missing_and_a_folder_named_twice(self):
        with tempfile.TemporaryDirectory() as folder:
            three = self.ten(folder, self.acted, leave_out=("feeling-04",))
            self.assertIn("goes the way it should: 9 of 10; not to be judged 1", self.says("score", *three))
            self.assertIn("the same folder twice", self.says("score", three[0], three[1], three[1]))
            shutil.rmtree(three[2])
            shutil.copytree(three[1], three[2])
            self.assertIn("are one take, copied", self.says("score", *three))

    def test_a_pause_is_neither_soft_nor_slow(self):
        with tempfile.TemporaryDirectory() as folder:
            one, other = Path(folder) / "a.wav", Path(folder) / "b.wav"
            tone(one, 4_000, 0.5)
            tone(other, 4_000, 0.5, pause=2.0)
            self.assertLess(abs(F.differs(F.of(one), F.of(other))), 1)


if __name__ == "__main__":
    unittest.main()
