"""python3 -B -I test_talked_on.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


T, D = load("talked", "talked_on.py"), load("day", "test_voice_among_people.py")


class TalkedOn(unittest.TestCase):
    def day(self, build, hole=0.8):
        """An answer from 10 to 14 s, silent from 10.1 on for `hole`; somebody speaks to the lamp from 10.1 to 13 s."""
        day = D.Day()
        day.somebody("ask", 5, 8, lamp=True)
        day.tell(10.12, "hearing/turn", line="you", state="speaking", since_us=int(10.1 * D.S))
        build(day)
        day.tell(13.2, "hearing/turn", line="you", state="ended", since_us=13 * D.S, words=True)
        day.tell(13.2, "hearing/line", line="you", final=True, words="secret words")
        day.tell(13.4, "call/verdict", line="you", settled=True, called={"open": True}, at_us=int(13.4 * D.S))
        day.lamp("a", 10, 14, "some secret words", line="ask", hole=hole)
        day.tell(10, "act/progress", id="d-a-s1", kind="speech", what="say", cause="d-a", at_us=10 * D.S, took_ms=100, status="started")
        return day

    def cause(self, build, **more):
        (one,) = T.talked_on([(row["at"], row["t"], row["b"]) for row in self.day(build, **more).rows])
        return [cause for cause, _ in one["causes"]]

    def test_what_let_it_go_on(self):
        pausing = lambda day, **more: day.tell(10.6, "hearing/turn", line="you", state="pausing", since_us=int(10.5 * D.S), **more)
        self.assertEqual(self.cause(lambda day: None), ["nothing"])
        self.assertEqual(self.cause(lambda day: None, hole=None), ["never silent"])
        self.assertEqual(self.cause(lambda day: pausing(day)), ["nothing"])
        self.assertEqual(self.cause(lambda day: pausing(day, words=False)), ['"no word"'])
        self.assertEqual(self.cause(lambda day: pausing(day) or day.tell(10.8, "call/pause", line="you", to_others=True, at_us=int(10.8 * D.S))), ['"not for you"'])
        # A verdict alone lets nothing go on while the line is open (`desk.rs`, `judged`).
        self.assertEqual(self.cause(lambda day: pausing(day) or day.tell(10.8, "call/verdict", line="you", settled=False, called={"open": False}, at_us=int(10.8 * D.S))), ["nothing"])
        # Said once it sounded again: not what let it.
        self.assertEqual(self.cause(lambda day: pausing(day) or day.tell(11.2, "call/pause", line="you", to_others=True, at_us=int(11.2 * D.S))), ["nothing"])
        # It stands though a pause is told once more behind it; a word read takes "no word" back, "not for others" that, a verdict for it both.
        others = lambda day, at, so=True: day.tell(at, "call/pause", line="you", to_others=so, at_us=int(at * D.S))
        opened = lambda day, at: day.tell(at, "call/verdict", line="you", settled=False, called={"open": True}, at_us=int(at * D.S))
        self.assertEqual(self.cause(lambda day: others(day, 10.6) or others(day, 10.8, False)), ["nothing"])
        self.assertEqual(self.cause(lambda day: others(day, 10.55) or pausing(day)), ['"not for you"'])
        self.assertEqual(self.cause(lambda day: others(day, 10.55) or pausing(day, words=False)), ["both"])
        self.assertEqual(self.cause(lambda day: pausing(day, words=False) or day.tell(10.7, "hearing/turn", line="you", state="resumed", since_us=int(10.7 * D.S), words=True)), ["nothing"])
        self.assertEqual(self.cause(lambda day: pausing(day, words=False) or others(day, 10.7) or opened(day, 10.75)), ["nothing"])

    def test_a_soft_moment_or_a_lost_piece_is_no_silence(self):
        """It never fell silent. From 10.3 to 10.5 s it's between two words, or the record lost those pieces (Echo on #13165, 30 December)."""
        there = lambda row: row["t"] == "speaker/played" and 10.29 * D.S <= row["b"]["start_us"] < 10.49 * D.S
        rows = self.day(lambda day: None, hole=None).rows
        soft = [dict(row, b=dict(row["b"], level=0.0)) if there(row) else row for row in rows]
        for some in (soft, [row for row in rows if not there(row)]):
            (one,) = T.talked_on([(row["at"], row["t"], row["b"]) for row in some])
            self.assertEqual([cause for cause, _ in one["causes"]], ["never silent"])

    def test_another_line_takes_its_place(self):
        """Somebody else begins and ends while they still speak: the voice keeps the newest line alone, and forgets them."""
        def build(day):
            day.tell(10.4, "hearing/turn", line="tv", state="speaking", since_us=int(10.35 * D.S))
            day.tell(10.7, "hearing/turn", line="tv", state="ended", since_us=int(10.6 * D.S))
        self.assertEqual(self.cause(build), ["another line"])
        # They're told again behind it: known again.
        self.assertEqual(self.cause(lambda day: build(day) or day.tell(10.8, "hearing/turn", line="you", state="resumed", since_us=int(10.75 * D.S))), ["nothing"])

    def test_it_prints_no_word(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(self.day(lambda day: None).rows, key=lambda row: row["at"]))
            sys.argv = ["talked_on.py", folder]
            T.main()
        self.assertNotIn("secret", out.getvalue())
        self.assertIn("talked on over: 1\n  nothing: 1\n", out.getvalue())
        self.assertIn("they spoke for 2.9 s: nothing at 0.80", out.getvalue())


if __name__ == "__main__":
    unittest.main()
