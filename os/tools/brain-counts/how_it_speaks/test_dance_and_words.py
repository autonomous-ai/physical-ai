"""python3 -B -I test_dance_and_words.py: made-up records alone."""
import contextlib, importlib.util, io, json, sys, tempfile, unittest, re
from pathlib import Path

HERE = Path(__file__).resolve().parent


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


A, D = load("dance", HERE / "dance_and_words.py"), load("day", HERE.parent / "voice_among_people" / "test_voice_among_people.py")


class Dance(unittest.TestCase):
    def ten(self, *cases):
        """Ten questions, 40 s apart. Each case: (the words' stop, when the dance begins and ends behind the answer's beginning, how it ends). None: it doesn't dance."""
        day, trials = D.Day(), []
        for n, name in enumerate(A.IDS):
            t = 100 + n * 40
            trials.append({"id": name, "said": [{"from": D.WALL + t * 1000, "to": D.WALL + (t + 2) * 1000}]})
            stopped, dance = cases[n] if n < len(cases) else (None, (0.5, 8, "done"))
            day.somebody(f"l{n}", t, t + 2, lamp=True)
            day.lamp(f"a{n}", t + 3, t + 8, "some secret words", line=f"l{n}", stopped=stopped)
            day.tell(t + 3, "act/progress", id=f"d-a{n}-s1", kind="speech", what="say", cause=f"d-a{n}", at_us=(t + 3) * D.S, took_ms=300, status="started")
            if dance:
                since, to, how = dance
                begins = dict(id=f"d-a{n}-1", kind="move", what="dance_529", cause=f"l{n}", asked_by=f"l{n}")
                day.tell(t + 3 + since, "act/progress", at_us=int((t + 3 + since) * D.S), took_ms=1, status="started", **begins)
                if to:
                    day.tell(t + 3 + to, "act/progress", at_us=int((t + 3 + to) * D.S), took_ms=1, status=how, why=None if how == "done" else "outranked", **begins)
        return day, trials

    def marks(self, *cases):
        day, trials = self.ten(*cases)
        return [(mark, why) for _, mark, _, why in A.judged([(row["at"], row["t"], row["b"]) for row in day.rows], trials)]

    def test_each_way_it_can_go(self):
        found = self.marks((None, (0.5, 8, "done")), (None, None), (None, (4.6, 12, "done")), (None, (0.5, 3, "stopped")), ("user_interrupted", (0.5, 8, "done")),
                           (None, (0.5, 36.5, "stopped")), (None, (0.5, None, None)))
        self.assertEqual(found[0], ("yes", "4.5 s together"))
        self.assertEqual(found[1], ("no", "no dance"))
        self.assertEqual(found[2], ("no", "0.4 s together"))
        self.assertEqual(found[3], ("no", "the dance stopped, outranked"))
        self.assertEqual(found[4][0], "no")
        self.assertIn("not said to its end", found[4][1])
        self.assertEqual(found[5], ("?", "the next question ended the dance"))
        self.assertEqual(found[6], ("?", "the dance's end isn't told"))
        self.assertEqual({mark for mark, _ in found[7:]}, {"yes"})

    def test_whose_dance_it_was(self):
        """Echo on #13165, 30 December: on a lamp the cause of a dance is the line and not the answer, and each other dance passed for it too."""
        def one(change):
            day, trials = self.ten()
            for row in day.rows:
                if row["t"] == "act/progress" and row["b"]["kind"] == "move" and row["b"]["cause"] == "l0":
                    change(row["b"])
            return next((mark, what, why) for _, mark, what, why in A.judged([(row["at"], row["t"], row["b"]) for row in day.rows], trials))
        self.assertEqual(one(lambda body: None)[0], "yes")
        # A mark in its words: nobody asked for it, and its cause is the line all the same.
        self.assertEqual(one(lambda body: body.pop("asked_by"))[0], "yes")
        for other in ({"cause": "m-7", "asked_by": None}, {"cause": "l9", "asked_by": "l9"}, {"cause": None, "asked_by": None}):
            self.assertEqual(one(lambda body: body.update(other)), ("no", "no dance; not this answer's: dance_529", "no dance"))
        # It danced under another name, perhaps: that's for a hand to read.
        self.assertEqual(one(lambda body: body.update(what="music_waltz"))[0], "yes")
        self.assertEqual(one(lambda body: body.update(what="sway")), ("?", "no dance", "it moved: sway"))

    def test_it_prints_no_word(self):
        day, trials = self.ten()
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()) as out:
            for name, rows in (("bus.jsonl", sorted(day.rows, key=lambda row: row["at"])), ("cases.jsonl", trials)):
                (Path(tmp) / name).write_text("".join(json.dumps(row) + "\n" for row in rows))
            sys.argv = ["dance_and_words.py", tmp]
            A.main()
        self.assertNotIn("secret", out.getvalue())
        self.assertIn("both to their end: 10 of 10; not to be judged 0", out.getvalue())

    def test_the_list_leaves_room_for_a_whole_dance(self):
        # "dance_long", for when somebody asks for one, is three recordings in a row; the next question comes aloud, and would end it.
        acts = Path(__file__).resolve().parents[3] / "acts"
        in_a_row = re.search(r'for dance in (\[.*\]):', (acts / "acts" / "dance_long.py").read_text())
        long = sum(one["step_ms"] * len(one["frames"]) for one in (json.loads((acts / "recordings" / f"{name}.json").read_text()) for name in json.loads(in_a_row[1]))) / 1000
        self.assertGreater(long, 30)
        for case in json.loads(Path(__file__).with_name("dance10.json").read_text())[1:]:
            self.assertGreater(case["say"][0][0], long + 5, case["id"])

    def test_the_rehearsal_over_any_record(self):
        day, _ = self.ten((None, (0.5, 8, "done")), (None, None), (None, (0.5, 8, "stopped")))
        day.tell(500, "act/progress", id="m-1", kind="move", what="look_up", at_us=500 * D.S, took_ms=1, status="started", cause="t-1")
        day.tell(501, "act/progress", id="m-1", kind="move", what="look_up", at_us=501 * D.S, took_ms=1, status="given_up", cause="t-1")
        with contextlib.redirect_stdout(io.StringIO()) as out:
            A.rehearse([(row["at"], row["t"], row["b"]) for row in day.rows])
        for line in ("a dance: dance_529 9", "another move: look_up 1", "whose the moves were: an answer's 9, another's 1", "10 answers judged as if they had been asked to dance: yes 8, no 2", "this doesn't know: given_up"):
            self.assertIn(line, out.getvalue())
        self.assertNotIn("secret", out.getvalue())


if __name__ == "__main__":
    unittest.main()
