"""python3 -B -I test_beside_its_voice.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


B, D = load("beside", "beside_its_voice.py"), load("day", "test_voice_among_people.py")
NIGHT = 1_798_052_400_000                                        # 02:00 where the lamp stands
SHIFT = NIGHT - D.WALL


def night(own=0, room=0, long=24):
    """Every 20 s an answer of 10 s. Of the answers `own` have a line without a word in them; of the silences behind, `room`."""
    day = D.Day()
    for n in range(long):
        day.lamp(f"a{n}", 20 * n + 10, 20 * n + 20, "some secret words")
        if n < own:
            day.somebody(f"own-{n}", 20 * n + 14, 20 * n + 14.3, words=False)
        if n < room:
            day.somebody(f"room-{n}", 20 * n + 25, 20 * n + 25.3, words=False)
    return [(row["at"] + SHIFT, row["t"], row["b"]) for row in day.rows]


class Beside(unittest.TestCase):
    def says(self, told, played=()):
        return B.verdict(*B.count(told, played), B.ROOMS[1])

    def test_the_three_answers(self):
        self.assertEqual(self.says(night(own=20, room=2)), "ITS OWN VOICE OPENS THEM")
        self.assertEqual(self.says(night(own=9, room=9)), "IT ISN'T ITS VOICE")
        self.assertEqual(self.says(night(own=14, room=6)), "NOT TO BE SAID: between")
        self.assertEqual(self.says(night(own=5, room=2)), "NOT TO BE SAID: too few")

    def test_its_minutes(self):
        minutes, lines = B.count(night(own=3), ())
        self.assertAlmostEqual(minutes["from one on", "sounds"], 4.1, delta=0.15)       # 24 answers of 10 s, and 0.3 s behind each
        self.assertAlmostEqual(minutes["from one on", "silent"], 23 * 8.5 / 60, delta=0.1)
        self.assertEqual(lines["from one on", "sounds", False], 3)
        self.assertFalse(any(room == "before one" for room, _ in minutes))

    def test_what_was_played_is_nobodys(self):
        """A line of ours over each of its answers, that nobody could read: not its own voice, and those moments aren't counted."""
        told = night(own=20, room=2)
        ours = [(NIGHT + int((20 * n + 14) * 1000), NIGHT + int((20 * n + 14.3) * 1000)) for n in range(20)]
        minutes, lines = B.count(told, ours)
        self.assertEqual(lines["from one on", "sounds", False], 0)
        self.assertLess(minutes["from one on", "sounds"], 3.1)

    def test_it_prints_no_word(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps({"t": topic, "at": at, "b": body}) + "\n" for at, topic, body in sorted(night(own=20, room=2), key=lambda row: row[0]))
            with open(os.path.join(folder, "cases.jsonl"), "w") as file:
                file.write(json.dumps({"id": "one", "said": [{"from": NIGHT - 9_000, "to": NIGHT - 8_000, "words": "secret"}]}) + "\n")
            B.main([folder])
        self.assertNotIn("secret", out.getvalue())
        self.assertIn("from one on: ITS OWN VOICE OPENS THEM", out.getvalue())


if __name__ == "__main__":
    unittest.main()
