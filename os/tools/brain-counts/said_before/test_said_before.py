"""python3 -B -I test_said_before.py: an invented run, counted by hand."""
import contextlib, importlib.util, io, json, os, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("said_before", os.path.join(HERE, "said_before.py"))
S = importlib.util.module_from_spec(spec)
spec.loader.exec_module(S)


def run(folder, name, said, begins=0):
    """Talks of (wait, pieces), ten seconds apart."""
    path = os.path.join(folder, name)
    os.mkdir(path)
    with open(os.path.join(path, "bus.jsonl"), "w") as out:
        row = lambda at, topic, body: out.write(json.dumps({"t": topic, "at": at, "b": body}) + "\n")
        for n, (wait, pieces) in enumerate(said):
            at, chars = begins + n * 10_000, 0
            row(at, "speak/say/goal/done", {"status": "ok", "request_bytes": 400})
            row(at + 5, "speak/say/goal/done", {"status": "ok", "request_bytes": 110})
            for nth, words in enumerate(pieces):
                for to in (None, 9):                     # told as it begins and once more with its end
                    row(at + wait + nth * 50, "voice/saying", {"of": f"{name}-{n}", "at": chars, "words": words, "from": 0, "to": to})
                chars += len(words)
    return path


class Said(unittest.TestCase):
    def test_what_is_counted(self):
        with tempfile.TemporaryDirectory() as folder:
            one = run(folder, "one", [(300, ["Okay. ", "Tea it is."]), (400, ["Let me look."]), (200, ["Okay."]), (900, ["It rains."])])
            two = run(folder, "two", [(240, ["Okay. ", "Tea it is."]), (1240, ["Okay."]), (500, ["A new one."]), (340, ["Let me look."])], 1_000_000)
            told = S.count([*S.talks(two), *S.talks(one)], (1, 2))
        self.assertEqual((told["talks"], told["pieces"], told["pieces said before"], told["first pieces said before"]), (8, 10, 5, 4))
        # "Okay." is the commonest of the first four, and begins two of the later four. One of them was late.
        self.assertEqual(told["kept"][1], {"hits": 2, "timed": 2, "waited, middle": 1240, "late": 1, "won a hit, middle": 1200, "won over all talks": 350})
        self.assertEqual((told["kept"][2]["hits"], told["late in all"], told["timed in all"]), (3, 1, 4))

    def test_no_word_comes_out(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            runs = [run(folder, f"r{n}", [(300, ["Okay."]), (300, [f"Secret {n}."])], n * 100_000) for n in range(5)]
            S.main([*runs])
            self.assertNotIn("Okay", out.getvalue())
            S.main([*runs, "--words"])
            self.assertIn("Okay.", out.getvalue())
            self.assertNotIn("Secret", out.getvalue())


unittest.main()
