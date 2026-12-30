"""python3 -B -I test_a_voice_begins_into_it.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


A, D = load("into", "a_voice_begins_into_it.py"), load("day", "test_voice_among_people.py")


class IntoIt(unittest.TestCase):
    def shown(self, first_known=9.0, second=(10.05, 10.6), second_for_lamp=False, first_for_lamp=False, world=None):
        """An answer from 10 s on that stands still for 0.4 s from 10.1 s. Others spoke before it, and again as it stands."""
        day = D.Day()
        day.lamp("one", 10, 12, "some secret words here", line="l-asker", hole=0.4)
        if world:
            day.tell(9.5, "world/state", **world)

        def line(name, begins, ends, judged, opened):
            at = begins
            while at < ends:
                day.tell(at, "hearing/turn", line=name, state="speaking", words=True, since_us=int(begins * D.S))
                at += 0.2
            day.tell(ends, "hearing/turn", line=name, state="ended", words=True, since_us=int(ends * D.S))
            day.tell(judged, "call/verdict", line=name, settled=True, called={"open": opened})

        line("l-secret-1", 8, 8.8, first_known, first_for_lamp)
        line("l-secret-2", *second, second[1] + 0.3, second_for_lamp)
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["a_voice_begins_into_it.py", folder]
            A.main()
        self.assertNotIn("secret", out.getvalue())
        return out.getvalue()

    def part(self, text, fact):
        return next(part for part in text.split("\n\n") if part.startswith(fact + ":"))

    def test_a_next_line_of_others_is_saved(self):
        text = self.shown()
        self.assertIn("stood still for 0.4 s", text)
        self.assertIn("for the lamp 0, not for it 1, never judged 0", text)
        part = self.part(text, "the line before")
        self.assertIn("1 such voices, judged 1\n  saved 0.4 s, 100%: held", part)
        self.assertIn("for the lamp in the end 0: too few", part)
        self.assertIn("two of the three facts aren't told", text)
        self.assertIn("0 such voices", self.part(text, "busy"))

    def test_one_that_was_for_the_lamp_is_harm(self):
        part = self.part(self.shown(second_for_lamp=True), "the line before")
        self.assertIn("for the lamp in the end 1", part)
        self.assertIn("known after 0.8 s", part)
        part = self.part(self.shown(second=(10.05, 12.5), second_for_lamp=True), "the line before")
        self.assertIn("more than 2 s 1: held", part)

    def test_what_was_not_known_yet_saves_nothing(self):
        for text in (self.shown(first_known=10.3), self.shown(first_for_lamp=True), self.shown(second=(9.7, 10.6))):
            part = self.part(text, "the line before")
            self.assertIn("0 such voices", part)
            self.assertIn("saved 0.0 s", part)

    def test_what_the_world_says(self):
        for world, fact in (({"talking_to": "each_other", "room": "quiet"}, "each other"), ({"talking_to": "unknown", "room": "busy"}, "busy")):
            text = self.shown(first_for_lamp=True, world=world)
            for name in A.FACTS:
                self.assertIn("saved 0.4 s" if name == fact else "saved 0.0 s", self.part(text, name))


if __name__ == "__main__":
    unittest.main()
