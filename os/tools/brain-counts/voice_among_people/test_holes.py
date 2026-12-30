"""python3 -B -I test_holes.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


H, D = load("holes", "holes.py"), load("day", "test_voice_among_people.py")


class Holes(unittest.TestCase):
    def told(self, came, *turns, settled=None):
        """One answer from 10 s on with a hole of 0.4 s after its first tenth of a second; all its sound is told as come at `came`."""
        day = D.Day()
        day.lamp("one", 10, 12, "some secret words here", hole=0.4)
        if came:
            day.tell(came, "voice/saying", of="d-one-s1", at=0, words="some secret words here", to=48_000, **{"from": 0})
        for at, state, words in turns:
            day.tell(at, "hearing/turn", line="l-secret", state=state, since_us=int(at * D.S), words=words)
        if settled:
            day.tell(settled, "call/verdict", line="l-secret", settled=True, called={"open": False})
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["holes.py", folder]
            H.main()
        self.assertNotIn("secret", out.getvalue())
        self.assertIn("a tenth of a second and more: 1\n", out.getvalue())
        return out.getvalue()

    def test_whose_it_was(self):
        self.assertIn("  neither: 1\n", self.told(9.9))
        self.assertIn("  its sound wasn't all there, no line: 1\n", self.told(11))
        self.assertIn("  a line: 1\n", self.told(9.9, (10.0, "pausing", None)))
        self.assertIn("  a line, and its sound wasn't all there: 1\n", self.told(11, (10.0, "pausing", None)))
        self.assertIn("isn't told; no line", self.told(None))

    def test_the_first_four_words_are_no_sentence(self):
        """The hole lies before a new piece: behind four words of a longer sentence, or behind a short whole one."""
        for words, where in (("It is warm and ", "in the middle of a sentence"), ("Let me look. ", "behind a whole sentence")):
            day = D.Day()
            day.lamp("one", 10, 12, words + "secret rest.", hole=0.4)
            first = next(row["b"] for row in day.rows if row["t"] == "speaker/played" and row["b"]["to"] > row["b"]["from"])["to"]
            day.tell(9.9, "voice/saying", of="d-one-s1", at=0, words=words, to=first, **{"from": 0})
            day.tell(10.4, "voice/saying", of="d-one-s1", at=len(words), words="secret rest.", to=48_000, **{"from": first})
            _, (hole,) = H.holes([(row["at"], row["t"], row["b"]) for row in day.rows])
            self.assertEqual((hole["sentence"], hole["ended"], hole["there"]), (0, where.startswith("behind"), False), where)

    def run_of(self, words, line=False, next_piece=True):
        """One answer with a hole of 0.4 s behind its first piece, `words`; the ids and clocks are the same in every such run."""
        day = D.Day()
        day.lamp("one", 10, 12, words + "secret rest.", hole=0.4)
        first = next(row["b"] for row in day.rows if row["t"] == "speaker/played" and row["b"]["to"] > row["b"]["from"])["to"]
        day.tell(9.9, "voice/saying", of="d-one-s1", at=0, words=words, to=first, **{"from": 0})
        if next_piece:
            day.tell(10.4, "voice/saying", of="d-one-s1", at=len(words), words="secret rest.", to=48_000, **{"from": first})
        if line:
            day.tell(10.0, "hearing/turn", line="l-secret", state="speaking", since_us=10 * D.S)
        return day

    def shown(self, *days):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            for n, day in enumerate(days):
                os.mkdir(os.path.join(folder, str(n)))
                with open(os.path.join(folder, str(n), "bus.jsonl"), "w") as file:
                    file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["holes.py", *(os.path.join(folder, str(n)) for n in range(len(days)))]
            H.main()
        self.assertNotIn("secret", out.getvalue())
        return out.getvalue()

    def test_two_runs_with_the_same_ids_and_clocks(self):
        text = self.shown(self.run_of("It is warm and "), self.run_of("Let me look. "))
        self.assertIn("it spoke 2 times; holes of a tenth of a second and more: 2", text)
        self.assertIn("no line was there: 2; in the middle of a sentence 1, behind a whole one 1, not told 0", text)
        self.assertIn("behind exactly its first 4 words: 1 of 1", text)
        self.assertIn("in the middle of a sentence (4 words, then 2)", text)
        self.assertIn("behind a whole sentence (3 words, then 2)", text)

    def test_four_words_after_four_others_are_not_the_first_four(self):
        """A whole_so_far boundary can leave another four-word piece before a pause."""
        first, later = "Please remember this for ", "the next time we "
        day = self.run_of(first + later)
        day.rows = [row for row in day.rows if row["t"] != "voice/saying"]
        day.tell(9.8, "voice/saying", of="d-one-s1", at=0, words=first, to=1200, **{"from": 0})
        day.tell(9.9, "voice/saying", of="d-one-s1", at=len(first), words=later, to=2400, **{"from": 1200})
        day.tell(10.4, "voice/saying", of="d-one-s1", at=len(first + later), words="meet.", to=48_000, **{"from": 2400})
        text = self.shown(day, self.run_of(first))
        self.assertIn("behind exactly its first 4 words: 1 of 2", text)
        self.assertIn("piece starts at character 25", text)
        self.assertIn("of these, 1 had late sound and no open line", text)
        self.assertNotIn(later, text)

    def test_missing_preceding_piece_leaves_its_offset_unknown(self):
        day = self.run_of("It is warm and ")
        day.rows = [row for row in day.rows if row["t"] != "voice/saying" or row["b"]["at"] != 0]
        text = self.shown(day)
        self.assertIn("not told 1", text)
        self.assertIn("piece starts at character ?", text)
        self.assertNotIn("behind exactly", text)

    def test_only_what_came_late_with_nobody_there_is_its_own(self):
        text = self.shown(self.run_of("It is warm and ", line=True))
        self.assertIn("that isn't told: 1; in the middle of a sentence 1,", text)
        self.assertIn("of these, 0 had late sound and no open line", text)
        # The next piece was never told: that stands beside it, and no longer falls out.
        text = self.shown(self.run_of("It is warm and ", next_piece=False))
        self.assertIn("that isn't told: 1; in the middle of a sentence 1,", text)
        self.assertNotIn("no line was there:", text)
        self.assertIn("  whether its sound was there isn't told, no line: 1\n", text)

    def test_after_a_power_cut_the_lamp_counts_anew(self):
        """The same as `a line`, and before it a longer day of another clock, eleven days ahead."""
        day, before = D.Day(), D.Day()
        for n in range(3):
            before.lamp(f"b{n}", 1_000_000 + n * 20, 1_000_002 + n * 20, "said before the cut")
        for row in before.rows:
            row["at"] -= 1_003_600_000
        day.lamp("one", 10, 12, "some words here now", hole=0.4)
        day.tell(9.9, "voice/saying", of="d-one-s1", at=0, words="some words here now", to=48_000, **{"from": 0})
        day.tell(10.0, "hearing/turn", line="l", state="pausing", since_us=10 * D.S)
        _, found = H.holes([(row["at"], row["t"], row["b"]) for row in before.rows + day.rows])
        self.assertEqual([H.cause(hole) for hole in found], ["a line"])

    def test_a_line_that_is_over_counts_until_it_is_settled(self):
        self.assertIn("all its sound was there; over, not settled (no word)", self.told(9.9, (9.0, "ended", False), settled=11))
        self.assertIn("  neither: 1\n", self.told(9.9, (8.0, "ended", False), settled=9))
        self.assertIn("  neither: 1\n", self.told(9.9, (9.0, "speaking", None)), "not told anew for a second: it is over")


if __name__ == "__main__":
    unittest.main()
