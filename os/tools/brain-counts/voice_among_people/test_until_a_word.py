"""python3 -B -I test_until_a_word.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


U, D = load("until", "until_a_word.py"), load("day", "test_voice_among_people.py")


class UntilAWord(unittest.TestCase):
    def test_scraps_and_speakers_over_its_voice(self):
        day = D.Day()
        day.lamp("story", 10, 20, "a long secret story of many words")
        turn = lambda at, line, state, since, **more: day.tell(at, "hearing/turn", line=line, state=state, since_us=int(since * D.S), **more)
        turn(12.05, "scrap", "speaking", 12.0)
        turn(12.4, "scrap", "pausing", 12.15)
        turn(12.6, "scrap", "pausing", 12.15, words=False)
        turn(13.9, "scrap", "ended", 13.8, words=False)
        turn(15.05, "spoke", "speaking", 15.0)
        turn(15.45, "spoke", "speaking", 15.0, words=True)
        turn(17.0, "spoke", "ended", 17.0, words=True)
        turn(18.05, "radio", "goes_on", 18.0)
        turn(30.0, "later", "speaking", 30.0)
        turn(31.0, "later", "ended", 31.0, words=True)
        day.tell(17.5, "call/verdict", line="spoke", settled=True, called={"open": True})
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["until_a_word.py", "--each", folder]
            U.main()
        text = out.getvalue()
        self.assertNotIn("secret", text)
        self.assertIn("lines that began over its voice: 2, a scrap with no word 1, somebody with words 1", text)
        self.assertIn("no word: the middle 600 ms", text)
        self.assertIn("their first word was known: the middle 450 ms", text)
        self.assertIn("there was sound for: the middle 150 ms, nine in ten 150; held for over 0.5 s: 1 of 1, over a second: 0", text)
        self.assertIn("tells the pause: the middle 250 ms, nine in ten 250, the most 250; not told 0", text)
        self.assertIn("no word: the middle 200 ms, nine in ten 200, the most 200; not told 0", text)
        self.assertIn("for the lamp 1", text)
        self.assertRegex(text, r"\| \d\d:\d\d:\d\d\.\d\d \| 150 \| no word \|")
        self.assertIn("words, for the lamp |", text)
        self.assertEqual(text.count("| no word |") + text.count("| words, "), 2)
        self.assertIn("scraps are 1 of 2, bar a third: held", text)
        self.assertIn("1 of 1, too few to say", text)


if __name__ == "__main__":
    unittest.main()
