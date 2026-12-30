"""python3 -B -I test_alarms_that_were_none.py"""
import contextlib, importlib.util, io, json, sys, tempfile, unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("alarms", Path(__file__).resolve().with_name("alarms_that_were_none.py"))
A = importlib.util.module_from_spec(spec)
spec.loader.exec_module(A)
S, WALL = 1_000_000, 1_798_000_000_000


def window(at, *kinds, own="clear", epoch=1, status="scored"):
    body = {"status": status, "window": {"start_us": at * S - S, "end_us": at * S, "completed_us": at * S + 1, "capture_epoch": epoch}, "own_voice": own,
            "kinds": [{"name": name, "score": score} for name, score in kinds]}
    return {"t": "ears/classes", "at": WALL + at * 1000, "b": body}


class Alarms(unittest.TestCase):
    def shown(self, *rows):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            (Path(folder) / "bus.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
            sys.argv = ["alarms_that_were_none.py", folder]
            A.main()
        return out.getvalue()

    def test_one_that_lasts_is_one_time_and_two_apart_are_two(self):
        siren = ("Siren", 0.6)
        text = self.shown(window(1, siren), window(2, siren), window(3, ("Speech", 0.9)), window(60, siren, own="present"))
        self.assertIn("4 windows", text)
        self.assertIn("at 0.5: 3 windows, first in 3, 2 times; at 0.7: 0 windows, first in 0, 0 times; own voice there at 0.5 as it began: 1: can't be told as it is", text)
        self.assertIn("Screaming: never among the five", text)

    def test_among_the_five_isnt_first(self):
        text = self.shown(window(1, ("Alarm", 0.4), ("Speech", 0.8)), window(2, ("Alarm", 0.2)))
        self.assertIn("Alarm: at 0.1: 2 windows, first in 1, 1 times; at 0.3: 1 windows, first in 0, 0 times", text)
        self.assertNotIn("can't be told", text)

    def test_a_new_beginning_of_the_microphone_is_another_time(self):
        siren = ("Siren", 0.6)
        self.assertIn("at 0.5: 2 windows, first in 2, 2 times", self.shown(window(1, siren), window(2, siren, epoch=2)))

    def test_nothing_heard_says_nothing(self):
        self.assertIn("nothing is said", self.shown(window(1, status="unavailable")))


if __name__ == "__main__":
    unittest.main()
