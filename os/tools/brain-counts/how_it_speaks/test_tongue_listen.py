"""python3 -B -I test_tongue_listen.py. Synthetic records only, no playback."""
import contextlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tongue_listen as L
from test_own_sound import O, record


class Tongue(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name) / "clips"
        self.folder.mkdir()
        self.folder.joinpath("tongue-01.wav").touch()
        self.folder.joinpath("tongue-02.wav").touch()

    def report(self):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            L.score(self.folder)
        return out.getvalue().splitlines()

    def test_two_listeners_from_one_cut(self):
        run = self.folder.parent / "run"
        run.mkdir()
        record(run, "tongue", skip=(4,), lost=(5,), twice=(8,))
        self.folder = run.parent / "cut"
        with contextlib.redirect_stdout(io.StringIO()):
            O.main(run, self.folder, "tongue")
        scripts = json.loads(Path(L.__file__).with_name("tongue10.json").read_text())
        for language, ids in [("de", [1, 3, 7, 9]), ("vi", [2, 6, 10])]:
            events = []
            def ask(text):
                events.append(text)
                return "r"
            L.listen(self.folder, language, ask, events.append)
            self.assertEqual(len(events), len(ids) * 2)
            for n, i in enumerate(ids):
                case = scripts[i - 1]
                self.assertEqual(events[2*n], self.folder / (case["id"] + ".wav"))
                self.assertTrue(events[2*n+1].startswith(case["say"][0][1] + "\n"))
                self.assertNotIn(case["want"].split(": ")[1], events[2*n+1])
            if language == "de":
                self.assertEqual(self.report()[-1], "Language only: 4 of 10 right, 0 wrong, 6 open")
        self.assertEqual(self.report()[-1], "Language only: 7 of 10 right, 0 wrong, 3 open")
        for i in (4, 5, 8):
            self.assertEqual(self.report()[i-1], f"tongue-{i:02} open")

    def test_replay_wrong_unsure_and_no_words(self):
        played = []
        keys = iter(["bad", "", " W ", "?"])
        for language in ("vi", "de"):
            L.listen(self.folder, language, lambda _: next(keys), played.append)
        self.assertEqual([p.stem for p in played], ["tongue-02", "tongue-02", "tongue-01"])
        self.assertEqual(self.report()[:2], ["tongue-01 open", "tongue-02 wrong"])
        self.assertEqual(self.report()[-1], "Language only: 0 of 10 right, 1 wrong, 9 open")
        self.assertEqual(json.loads((self.folder / "de.json").read_text()), {"tongue-01": "open"})
        for line in self.report()[:-1]:
            self.assertRegex(line, r"^tongue-\d\d (right|open|wrong)$")

    def test_no_listener(self):
        self.assertEqual(self.report()[-1], "Language only: 0 of 10 right, 0 wrong, 10 open")

    def test_no_second_vote_or_credit_after_clip_loss(self):
        L.listen(self.folder, "de", lambda _: "r", lambda _: None)
        with self.assertRaises(SystemExit):
            L.listen(self.folder, "de", lambda _: "w", lambda _: None)
        self.assertEqual(self.report()[0], "tongue-01 right")
        (self.folder / "tongue-01.wav").unlink()
        self.assertEqual(self.report()[0], "tongue-01 open")

    def test_no_credit_on_player_failure_or_interruption(self):
        def failed(path):
            raise subprocess.CalledProcessError(1, "afplay")
        with self.assertRaises(subprocess.CalledProcessError):
            L.listen(self.folder, "de", lambda _: "r", failed)
        (self.folder / "tongue-03.wav").touch()
        def interrupted(text):
            if "sleep well" in text:
                return "r"
            raise EOFError
        with self.assertRaises(EOFError):
            L.listen(self.folder, "de", interrupted, lambda _: None)
        self.assertFalse((self.folder / "de.json").exists())

    def test_the_list_that_is_all_vietnamese(self):
        """Ten more, none of them tonight's; one listener hears them all, and nobody is asked for the other language."""
        first, more = L.questions(), L.questions("tongue10vi")
        self.assertEqual({language for language, _ in more.values()}, {"vi"})
        self.assertFalse({ask for _, ask in first.values()} & {ask for _, ask in more.values()})
        heard = []
        for name in more:
            (self.folder / f"{name}.wav").touch()
        L.listen(self.folder, "vi", lambda text: heard.append(text) or "r", lambda _: None, "tongue10vi")
        self.assertEqual(len(heard), 10)
        with contextlib.redirect_stdout(io.StringIO()) as out:
            L.score(self.folder, "tongue10vi")
        self.assertIn("10 of 10 right, 0 wrong, 0 open", out.getvalue())
        with self.assertRaises(ValueError):
            L.score(self.folder)

    def test_no_mark_of_one_list_counts_for_the_other(self):
        """Rebrand's (#13196, 30 December, 11:58): the five in Vietnamese of the mixed list, scored as the other; the other's clips under a forgotten flag; the wrong record in the cutter."""
        L.listen(self.folder, "vi", lambda _: "r", lambda _: None)
        with self.assertRaises(ValueError):
            L.score(self.folder, "tongue10vi")
        for path in self.folder.iterdir():
            path.unlink()
        (self.folder / "tonguevi-02.wav").touch()
        with self.assertRaises(SystemExit):
            L.listen(self.folder, "vi", self.fail, self.fail)
        run = self.folder.parent / "run"
        run.mkdir()
        record(run, "tongue")
        with self.assertRaises((SystemExit, ValueError)), contextlib.redirect_stdout(io.StringIO()):
            O.main(run, self.folder.parent / "cut", "tonguevi")
        self.assertFalse(list(self.folder.parent.glob("cut/*.wav")))
        run = self.folder.parent / "vi"
        run.mkdir()
        record(run, "tonguevi")
        with contextlib.redirect_stdout(io.StringIO()):
            O.main(run, self.folder.parent / "cutvi", "tonguevi")
        self.assertEqual(len(list(self.folder.parent.glob("cutvi/tonguevi-*.wav"))), 10)

    def test_corrupt_or_wrong_language_marks(self):
        for bad in ["{}", {"tongue-02": "right"}, {"tongue-01": "yes"}, {"unknown": "right"}]:
            (self.folder / "de.json").write_text(json.dumps(bad))
            with self.assertRaises(ValueError):
                self.report()


if __name__ == "__main__":
    unittest.main()
