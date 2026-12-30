"""python3 -B -I test_to_the_sentences_end.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


T, D = load("to_the_end", "to_the_sentences_end.py"), load("day", "test_voice_among_people.py")
RATE = 24_000


class ToTheEnd(unittest.TestCase):
    def shown(self, pieces, second=(10.05, 10.7), second_for_lamp=False, first_for_lamp=False, known=None):
        """An answer from 10 s on, that stands still for 1 s behind its first tenth of a second. `pieces`: (from s, to s, words)."""
        day = D.Day()
        day.lamp("one", 10, 13, "some secret words here", line="l-asker", hole=1.0)
        day.rows = [row for row in day.rows if row["t"] != "voice/saying"]
        for begins, ends, words in pieces:
            day.tell(9.9, "voice/saying", of="d-one-s1", at=0, words=words, to=None if ends is None else int(ends * RATE), **{"from": int(begins * RATE)})

        def line(name, begins, ends, judged, opened):
            at = begins
            while at < ends:
                day.tell(at, "hearing/turn", line=name, state="speaking", words=True, since_us=int(begins * D.S))
                at += 0.2
            day.tell(ends, "hearing/turn", line=name, state="ended", words=True, since_us=int(ends * D.S))
            day.tell(judged, "call/verdict", line=name, settled=True, called={"open": opened})

        line("l-secret-1", 8, 8.8, 9.0, first_for_lamp)
        line("l-secret-2", *second, known or second[1] + 0.1, second_for_lamp)
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["to_the_sentences_end.py", folder]
            T.main()
        self.assertNotIn("secret", out.getvalue())
        return out.getvalue()

    def test_a_hole_within_a_sentence_is_gone_when_the_voice_is_over_by_its_end(self):
        text = self.shown([(0, 1.0, "One secret sentence."), (1.0, 2.0, "Another.")])
        self.assertIn("within a sentence 1, between two 0, not told 0", text)
        self.assertIn("the line before: 1 such voices", text)
        self.assertIn("in the middle 0.9 s", text)
        self.assertIn("holes gone 1 of 1: held (bar: half); only moved to the sentence's end 0", text)

    def test_it_only_moves_where_the_voice_goes_on(self):
        long = (10.05, 11.6)
        self.assertIn("holes gone 0 of 1: MISSED (bar: half); only moved to the sentence's end 1", self.shown([(0, 1.0, "One secret sentence."), (1.0, 2.0, "Another.")], long))
        # Nothing comes behind it: it has said all it had.
        self.assertIn("holes gone 1 of 1", self.shown([(0, 1.0, "One secret sentence.")], long))

    def test_a_sentence_in_two_pieces_ends_with_the_second(self):
        text = self.shown([(0, 0.1, "One secret "), (0.1, 1.5, "sentence."), (1.5, 2.0, "Another.")])
        self.assertIn("within a sentence 1", text)
        self.assertIn("in the middle 1.4 s", text)

    def test_between_two_sentences_and_not_told(self):
        self.assertIn("within a sentence 0, between two 1", self.shown([(0, 0.1, "Yes."), (0.1, 2.0, "Another secret.")]))
        self.assertIn("not told 1", self.shown([(0, None, "One secret sentence.")]))

    def test_whoever_meant_the_lamp(self):
        pieces = [(0, 2.0, "One long secret sentence.")]
        text = self.shown(pieces, second_for_lamp=True)
        self.assertIn("meant the lamp 1, not told 0; spoken over for more than 1.5 s 0: held", text)
        self.assertIn("spoken over for 0.7 s", text)
        text = self.shown(pieces, second=(10.05, 13), second_for_lamp=True)
        self.assertIn("more than 1.5 s 1: MISSED", text)
        self.assertIn("spoken over for 1.9 s", text)

    def test_behind_a_line_for_the_lamp_nothing_changes(self):
        text = self.shown([(0, 1.0, "One secret sentence.")], first_for_lamp=True)
        self.assertIn("the line before: 0 such voices", text)
        self.assertIn("holes gone 0 of 1", text)


if __name__ == "__main__":
    unittest.main()
