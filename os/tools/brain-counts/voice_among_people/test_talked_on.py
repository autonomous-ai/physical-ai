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
        self.assertEqual(self.cause(lambda day: pausing(day)), ["a pause"])
        self.assertEqual(self.cause(lambda day: pausing(day, words=False)), ['"no word"'])
        self.assertEqual(self.cause(lambda day: pausing(day) or day.tell(10.8, "call/verdict", line="you", settled=False, called={"open": False}, at_us=int(10.8 * D.S))), ['"not for you"'])
        # Said once it sounded again: not what let it.
        self.assertEqual(self.cause(lambda day: pausing(day) or day.tell(11.2, "call/verdict", line="you", settled=False, called={"open": False}, at_us=int(11.2 * D.S))), ["a pause"])

    def test_a_soft_moment_or_a_lost_piece_is_no_silence(self):
        """It never fell silent. From 10.3 to 10.5 s it's between two words, or the record lost those pieces (Echo on #13165, 30 December)."""
        there = lambda row: row["t"] == "speaker/played" and 10.29 * D.S <= row["b"]["start_us"] < 10.49 * D.S
        rows = self.day(lambda day: None, hole=None).rows
        soft = [dict(row, b=dict(row["b"], level=0.0)) if there(row) else row for row in rows]
        for some in (soft, [row for row in rows if not there(row)]):
            (one,) = T.talked_on([(row["at"], row["t"], row["b"]) for row in some])
            self.assertEqual([cause for cause, _ in one["causes"]], ["never silent"])

    def test_what_is_told_as_its_sound_is_on_its_way_did_not_let_it(self):
        """A pause is told at 10.6, its sound is there at 10.9. That they go on is told at 10.87: too late to stop it, and no reason for it."""
        def build(day, again):
            day.tell(10.6, "hearing/turn", line="you", state="pausing", since_us=int(10.5 * D.S))
            day.tell(again, "hearing/turn", line="you", state="resumed", since_us=int(again * D.S))
        self.assertEqual(self.cause(lambda day: build(day, 10.87)), ["a pause"])
        # Told in time, and it went on all the same: then nothing that was told explains it.
        self.assertEqual(self.cause(lambda day: build(day, 10.7)), ["nothing"])

    def test_not_for_you_stands_until_it_is_taken_back(self):
        """As `loud12-tv` 20:44:58 and `its-story20` 19:55:23: told "not for you", then "resumed" or "pausing" once more, and its sound 0.09 s behind the verdict."""
        def build(day, *more):
            day.tell(10.6, "call/verdict", line="you", settled=False, called={"open": False}, at_us=int(10.6 * D.S))
            for at, topic, body in more:
                day.tell(at, topic, line="you", **body)
        resumed = (10.7, "hearing/turn", dict(state="resumed", since_us=int(10.7 * D.S)))
        self.assertEqual(self.cause(lambda day: build(day, resumed)), ['"not for you"'])
        self.assertEqual(self.cause(lambda day: build(day, resumed, (10.75, "call/verdict", dict(settled=False, called={"open": True}, at_us=int(10.75 * D.S))))), ["nothing"])
        # The mind's word at a pause is on a topic of its own.
        others = lambda yes: (10.65, "call/pause", dict(until_us=1, finished="not_known", to_others=yes, at_us=int(10.65 * D.S)))
        self.assertEqual(self.cause(lambda day: day.tell(others(True)[0], "call/pause", line="you", **others(True)[2])), ['"not for you"'])
        self.assertEqual(self.cause(lambda day: build(day, others(False))), ["nothing"])
        # And "no word" until one is read.
        def silent(day, *read):
            day.tell(10.5, "hearing/turn", line="you", state="pausing", since_us=int(10.4 * D.S), words=False)
            day.tell(10.7, "hearing/turn", line="you", state="resumed", since_us=int(10.7 * D.S), **dict(read))
        self.assertEqual(self.cause(lambda day: silent(day)), ['"no word"'])
        self.assertEqual(self.cause(lambda day: silent(day, ("words", True))), ["nothing"])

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
