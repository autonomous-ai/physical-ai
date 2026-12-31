"""python3 -B -I test_packed.py: a list played counts the same however the lamp's record is packed, and one that can't be read is no empty list. Made-up records alone."""
import gzip, importlib.util, json, lzma, subprocess, sys, tempfile, unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


dances, sound, enough = load("test_dance_and_words"), load("test_own_sound"), load("test_enough")


def says(script, *args):
    done = subprocess.run([sys.executable, "-B", "-I", str(HERE / script), *map(str, args)], capture_output=True, text=True)
    return done.returncode, done.stdout


def packed(run, how):
    for path in list(run.glob("*.jsonl")):
        plain = path.read_bytes()
        for end in how:
            (run / (path.name + end)).write_bytes({".gz": gzip.compress, ".xz": lzma.compress, "": lzma.compress}[end](plain))
        if "" not in how:
            path.unlink()


class Packed(unittest.TestCase):
    # As the lamp calls its own: packed under the plain name too, and the same record in two ways.
    WAYS = ((".gz",), (".xz",), ("",), (".gz", ".xz"))

    def same(self, make, script, *more):
        """What `script` says of the run that `make` writes, plain and packed in each way; and that a broken one is told."""
        with tempfile.TemporaryDirectory() as folder:
            told = []
            for n, how in enumerate(((), *self.WAYS)):
                run = Path(folder) / f"run{n}"
                run.mkdir()
                make(run)
                if how:
                    packed(run, how)
                told.append(says(script, run, *(Path(folder) / f"{one}{n}" for one in more[:1]), *more[1:]))
            self.assertEqual(told[0][0], 0)
            for how, one in zip(self.WAYS, told[1:]):
                self.assertEqual(one, told[0], how)
            for path in run.glob("*.jsonl.gz"):
                path.unlink()
            for path in run.glob("*.jsonl.xz"):
                path.write_bytes(path.read_bytes()[:-20])
            self.assertNotEqual(says(script, run, *(Path(folder) / f"{one}broken" for one in more[:1]), *more[1:])[0], 0, "a broken one")
            return told[0][1]

    def test_the_dances(self):
        def make(run):
            day, trials = dances.Dance().ten()
            for name, rows in (("bus.jsonl", sorted(day.rows, key=lambda row: row["at"])), ("cases.jsonl", trials)):
                (run / name).write_text("".join(json.dumps(row) + "\n" for row in rows))
        self.assertIn("both at once and both to their end: 10 of 10", self.same(make, "dance_and_words.py"))

    def test_its_own_sound(self):
        self.assertIn("10", self.same(lambda run: sound.record(run, "feeling"), "own_sound.py", "clips", "feeling"))

    def test_enough(self):
        with tempfile.TemporaryDirectory() as folder:
            for n, how in enumerate(((), *self.WAYS)):
                run = Path(folder) / str(n)
                run.mkdir()
                (run / "cases.jsonl").write_text("".join(json.dumps({"id": one}) + "\n" for one in range(200)))
                if how:
                    packed(run, how)
                self.assertEqual(len(enough.enough.rows(run)), 200, how)


if __name__ == "__main__":
    unittest.main()
