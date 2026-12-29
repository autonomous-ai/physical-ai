"""python3 -B -I test_what_broke_it.py"""
import contextlib, importlib.util, io, json, os, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


B, D = load("broke", "what_broke_it.py"), load("day", "test_voice_among_people.py")


class Broke(unittest.TestCase):
    def one(self, build, stopped="user_interrupted"):
        day = D.Day()
        day.somebody("ask", 5, 8, lamp=True)
        build(day)
        day.lamp("a", 10, 13, "some secret words", line="ask", stopped=stopped)
        day.tell(10, "act/progress", id="d-a-s1", kind="speech", what="say", cause="d-a", at_us=10 * D.S, took_ms=100, status="started")
        return day, [one["cause"] for one in B.broken([(row["at"], row["t"], row["b"]) for row in day.rows])]

    def test_what_ended_it(self):
        self.assertEqual(self.one(lambda day: None)[1], ["nothing told"])
        self.assertEqual(self.one(lambda day: None, stopped=None)[1], [])
        self.assertEqual(self.one(lambda day: day.tell(12.8, "hearing/turn", line="radio", state="goes_on", since_us=9 * D.S))[1], ["a line it didn't count"])
        # Not told anew for three seconds: it isn't there any more.
        self.assertEqual(self.one(lambda day: day.tell(10, "hearing/turn", line="radio", state="goes_on", since_us=9 * D.S))[1], ["nothing told"])
        self.assertEqual(self.one(lambda day: day.tell(12.8, "hearing/turn", line="ask", state="resumed", since_us=int(12.8 * D.S)))[1], ["the asker went on"])
        self.assertEqual(self.one(lambda day: day.tell(12.5, "mind/decision", id="d-b", cause="line", cause_id="l-old"))[1], ["a newer decision"])
        # Over and judged before it began: it isn't there any more.
        self.assertEqual(self.one(lambda day: day.somebody("before", 8.5, 9, lamp=False))[1], ["nothing told"])

    def test_it_prints_no_word(self):
        day, _ = self.one(lambda day: day.tell(12.8, "hearing/turn", line="secret-radio", state="goes_on", since_us=9 * D.S, words=True))
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as out:
            with open(os.path.join(folder, "bus.jsonl"), "w") as file:
                file.writelines(json.dumps(row) + "\n" for row in sorted(day.rows, key=lambda row: row["at"]))
            sys.argv = ["what_broke_it.py", folder]
            B.main()
        self.assertNotIn("secret", out.getvalue())
        self.assertIn("nobody speaking into it: 1\n  a line it didn't count: 1\n", out.getvalue())
        self.assertIn("its ask stopped, why user_interrupted, by person", out.getvalue())
        self.assertIn("after 3.0 s", out.getvalue())


if __name__ == "__main__":
    unittest.main()
