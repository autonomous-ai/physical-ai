import io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import live_late as w


def line(name, at, told, end, by="nova"):
    row = lambda ms, topic, **b: {"header": {"topic": topic, "at_unix_ms": 1_000_000 + at + ms}, "payload": {"line": name, **b}}
    said = lambda ms, **b: row(ms, "hearing/line", sound={"heard_by": by, "for_ms": 1_500}, words="w", **b)
    return [row(0, "hearing/turn", state="pausing", since_us=at + 1)] + ([said(told, until_us=at + 1)] if told else []) + [said(end, final=True)]


class Late(unittest.TestCase):
    def test_each_late_line_has_one_reason(self):
        rows = line("x-1", 0, 300, 900) + line("x-2", 10_000, None, 2_400) + line("x-3", 20_000, 1_500, 1_900) + line("x-4", 30_000, None, 1_800) + line("x-5", 40_000, None, 3_000, by="parakeet")
        with tempfile.TemporaryDirectory() as folder:
            run, journal = os.path.join(folder, "run"), os.path.join(folder, "journal.txt")
            os.mkdir(run)
            with open(os.path.join(run, "bus.jsonl"), "w") as out:
                out.writelines(json.dumps(one) + "\n" for one in rows)
            with open(journal, "w") as out:
                out.write("Dec 29 10:00:01 lamp pai-hear[1]: line x-2: no last words in time\n")
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([run, "--journal", journal])
            for part in ("4 lines heard live, the middle 1.65 s; 3 over 1.0 s", "| not in time | 1 | 1 |", "| only at its end | 1 | 1 |", "| late, and told | 1 | - |", "| …x-2 | 2.40 | not in time | 1.5 | 2.40 |"):
                self.assertIn(part, told.getvalue())
            self.assertIn("in bunches: 3 of 3 late ones lie within a minute of another; by chance 3.0 would", told.getvalue())
            second = os.path.join(folder, "second.txt")
            with open(second, "w") as out:
                out.write("Dec 29 10:00:02 lamp pai-hear[1]: line x-3: no live connection as it began\n")
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([run, "--journal", journal, "--journal", second])
            for part in ("| begun without it | 1 | 1 |", "| not in time | 1 | 1 |"):
                self.assertIn(part, told.getvalue())
            with open(journal, "w") as out:
                out.write("nothing\n")
            with self.assertRaises(SystemExit):
                w.main([run, "--journal", journal])

    def test_within_a_minute_of_another(self):
        self.assertEqual([w.near(times) for times in ([], [5], [0, 60_000], [0, 60_001], [500_000, 0, 30_000, 900_000])], [0, 0, 2, 0, 2])


if __name__ == "__main__":
    unittest.main()
