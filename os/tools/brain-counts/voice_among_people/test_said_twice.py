"""python3 -B -I test_said_twice.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


T, D = load("twice", "said_twice.py"), load("day", "test_voice_among_people.py")
CLOCK = lambda at: T.datetime.datetime.fromtimestamp(D.WALL / 1000 + at, T.V.ZONE).strftime("%H:%M:%S")


class Twice(unittest.TestCase):
    def told(self, second="Mind the secret step", journal=None, visit=(1, 1), face=(7, 7)):
        day = D.Day()
        day.lamp("first", 100, 102, "mind the secret step")
        day.lamp("then", 190, 192, second)
        for at in range(90, 200):
            now = at >= 150
            entries = [{"n": 1, "kind": "arrived", "at_us": 150 * D.S}] if now else []
            day.tell(at + 0.2, "world/state", people_in_view=1, here={"someone": True, "since_us": visit[now]}, people=[{"face": {"n": face[now]}, "person": "p-secret"}], happened={"entries": entries})
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["said_twice.py", folder]
            if journal is not None:
                name = os.path.join(folder, "mind.txt")
                with open(name, "w") as file:
                    file.write("\n".join(journal))
                sys.argv += ["--journal", name]
            T.main()
        self.assertNotIn("secret", out.getvalue())
        return out.getvalue()

    def test_the_three_cases(self):
        line = lambda at, how: f"Dec 29 {CLOCK(at)} lamp pai-mind[7]: pai-mind: it said just these words 1 minute ago: a reason to say them once more: {how}"
        other = f"Dec 29 {CLOCK(188)} lamp pai-mind[7]: pai-mind: line secret: they count on the answer: no"
        for lines, case in (([line(188, 'Some("yes"), New')], "asked, a yes"), ([line(188, "None, New")], "asked, no answer"), ([other], "never asked"), ([line(120, 'Some("yes"), New')], "never asked")):
            text = self.told(journal=lines)
            self.assertIn(f"before the second: {case}\n", text)
            self.assertIn("4 and 4 words, the very same", text)

    def test_the_visit_and_who_is_there(self):
        self.assertIn("the visit: the same; people in view 1, then 1; faces with a number 1, then 1, there both times 1\n  happened in between: arrived 1", self.told())
        self.assertIn("the visit: another; people in view 1, then 1; faces with a number 1, then 1, there both times 0", self.told(visit=(1, 2), face=(7, 8)))
        self.assertIn("in the whole of each visit: 1, then 1, the same in both 0", self.told(visit=(1, 2), face=(7, 8)))
        self.assertIn("in the whole of each visit: 1, then 1, the same in both 1", self.told(visit=(1, 2)))
        self.assertNotIn("the whole of each visit", self.told())

    def test_nearly_the_same_is_said_so(self):
        self.assertIn("4 and 4 words, NOT the very same", self.told(second="mind the secret stairs"))
        self.assertIn("within two minutes: 0", self.told(second="something else altogether now"))


if __name__ == "__main__":
    unittest.main()
