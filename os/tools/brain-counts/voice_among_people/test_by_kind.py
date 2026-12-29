"""python3 -B -I test_by_kind.py"""
import importlib.util, os, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


K, D = load("kinds", "by_kind.py"), load("day", "test_voice_among_people.py")


class ByKind(unittest.TestCase):
    def one(self, build, late=100, seconds=3):
        """One answer from 10 s on, after a line that asked for it; `build` adds what happens."""
        day = D.Day()
        day.somebody("ask", 5, 8, lamp=True)
        more = build(day) or {}
        day.lamp("a", 10, 10 + seconds, "some words", line="ask", **more)
        day.tell(10, "act/progress", id="d-a-s1", kind="speech", what="say", cause="d-a", at_us=10 * D.S, took_ms=late, status="started")
        (found,) = K.cases([(row["at"], row["t"], row["b"]) for row in day.rows])
        return found["kind"], found["wrong"]

    def test_each_kind_and_what_is_wrong_with_it(self):
        nothing = lambda day: None
        self.assertEqual(self.one(nothing), ("a short answer", []))
        self.assertEqual(self.one(nothing, late=1_400), ("a short answer", ["late"]))
        self.assertEqual(self.one(nothing, seconds=12), ("a long story", []))
        self.assertEqual(self.one(lambda day: {"hole": 0.4}), ("a short answer", ["a hole in its sound"]))
        self.assertEqual(self.one(lambda day: {"stopped": "user_interrupted"}), ("a short answer", ["not said to its end"]))
        scrap = lambda day: day.somebody("scrap", 10.1, 10.2, words=False) or {"hole": 0.4}
        self.assertEqual(self.one(scrap), ("a short answer", ["stood still for a sound without a word"]))
        other = lambda day: day.somebody("other", 11, 12, lamp=False)
        self.assertEqual(self.one(other), ("you talk over it", []))
        self.assertEqual(self.one(lambda day: other(day) or {"stopped": "user_interrupted"}), ("you talk over it", ["ended by somebody else's words"]))
        # They speak to it 0.1 s before it falls silent, and 2 s before.
        self.assertEqual(self.one(lambda day: day.somebody("you", 12.9, 14, lamp=True) or {"stopped": "user_interrupted"}), ("you talk over it", []))
        self.assertEqual(self.one(lambda day: day.somebody("you", 11, 14, lamp=True) or {"stopped": "user_interrupted"}), ("you talk over it", ["talked on over whoever spoke to it"]))


if __name__ == "__main__":
    unittest.main()
