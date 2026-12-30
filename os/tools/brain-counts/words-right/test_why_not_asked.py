import io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import why_not_asked as w


def row(clock, line, asked, last, since, newest, unanswered=""):
    return (f"2026-12-29T{clock}+0700 lamp pai-hear[1]: line {line}, called among others: asked whose words {asked} times, last {last}{unanswered}; "
            f"{since} results since, the newest {newest:.1f} s before its end, 9 words, 3 from the name on, 0.4 s behind the sound\n")


class WhyNotAsked(unittest.TestCase):
    def told(self, text, *more):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "journal.txt")
            with open(path, "w") as out:
                out.write(text)
            told = io.StringIO()
            with redirect_stdout(told):
                w.main([path, path, *more])
            return told.getvalue()

    def test_the_three_holes_and_what_is_none(self):
        ago = "{:.1f} s before its end".format
        text = self.told("a line of another kind\n" + row("20:00:01", "x-line-1", 1, ago(17.5), 0, 17.6) + row("20:00:02", "x-line-2", 1, ago(17.5), 4, 0.2, ", no answer yet")
                         + row("20:00:03", "x-line-3", 2, ago(9), 1, 8.6) + row("20:00:04", "x-line-4", 0, "never", 5, 6.0) + row("20:00:05", "x-line-5", 7, ago(0.3), 0, 0.4)
                         + row("20:00:06", "x-line-6", 1, ago(0.2), 0, 0.3, ", no answer yet"))
        self.assertIn("6 calls among others stood open to their end", text)
        for k, count in (("a", 1), ("b or d", 1), ("c", 1), ("never", 1), ("-", 2)):
            self.assertIn(f"| {k} | {w.KINDS[k]} | {count} |", text)
        self.assertIn("| 20:00:03 | c | 2 | 9.0 | 1 | 8.6 | 3 of 9 | 0.4 |", text)

    def test_nobody_was_asked_and_its_reading_had_just_come(self):
        # As in print 3961: six such lines had stood there as "asked just before its end".
        text = self.told(row("08:36:54", "x-line-1", 0, "never", 5, 0.4) + row("08:37:03", "x-line-2", 1, "0.4 s before its end", 1, 0.0) + row("08:37:09", "x-line-3", 0, "never", 5, 3.0))
        for k in ("soon", "-", "never"):
            self.assertIn(f"| {k} | {w.KINDS[k]} | 1 |", text)
        self.assertIn("| 08:36:54 | soon | 0 | - | 5 | 0.4 |", text)

    def test_an_answer_that_all_is_theirs_is_no_missing_one(self):
        said = lambda at, line, until, words: {"t": "hearing/line", "at": at, "b": {"line": line, "since_name": True, "until_us": until, "words": words}}
        answer = lambda at, line, until, theirs=None: {"t": "call/pause", "at": at, "b": {"line": line, "until_us": until, "finished": "yes" if theirs else "no", **({"theirs": theirs} if theirs else {})}}
        rows = [said(1, "x-1", 10, "film film Hey Lamp what time"), answer(2, "x-1", 10, [2, 6]), said(1, "x-2", 10, "film Hey Lamp"),
                said(1, "x-3", 10, "Hey Lamp"), answer(2, "x-3", 10, [0, 2]), said(3, "x-3", 20, "Hey Lamp and more film"),
                said(1, "x-4", 10, "Hey Lamp what"), {"t": "hearing/line", "at": 5, "b": {"line": "x-4", "final": True}}, answer(6, "x-4", 10, [0, 3])]
        journal = "".join(row("20:00:01", line, 1, "9.0 s before its end", 0, 9.0, ", no answer yet") for line in ("x-1", "x-2", "x-3", "x-4"))
        with tempfile.TemporaryDirectory() as folder:
            for name, text in (("bus.jsonl", "".join(json.dumps(one) + "\n" for one in rows)), ):
                with open(os.path.join(folder, name), "w") as out:
                    out.write(text)
            told = self.told(journal, "--bus", folder)
            self.assertIn(f"| d | {w.KINDS['d']} | 1 |", told)
            self.assertIn(f"| b | {w.KINDS['b']} | 3 |", told)
            with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                out.write(json.dumps(rows[0]) + "\n")
            with self.assertRaises(SystemExit):
                self.told(journal, "--bus", folder)

    def test_only_some_minutes_and_none_proves_nothing(self):
        text = row("20:00:01", "x-line-1", 1, "5.0 s before its end", 0, 5.1)
        self.assertIn("1 calls", self.told(text, "--from", "20:00:00", "--to", "20:01:00"))
        for journal, more in ((text, ("--from", "21:00:00")), ("nothing of it\n", ())):
            with self.assertRaises(SystemExit):
                self.told(journal, *more)

    def test_a_journal_may_tell_its_time_in_other_ways(self):
        said = row("20:00:01", "ab12-line-1", 1, "5.0 s before its end", 0, 5.1).split("]: ", 1)[1]
        for text in ("1798635601.123456 lamp pai-hear[1]: " + said, json.dumps({"__REALTIME_TIMESTAMP": "1798635601123456", "MESSAGE": said.strip()}) + "\n",
                     json.dumps({"MESSAGE": said.strip(), "__REALTIME_TIMESTAMP": "1798635601123456"}) + "\n"):
            self.assertIn("| 20:00:01 |", self.told(text), text)
        with self.assertRaises(SystemExit) as stopped:
            self.told(said)
        self.assertIn("no time in it; its shape: xxxx xx99-xxxx-9,", str(stopped.exception))

    def test_a_line_written_otherwise_is_no_zero(self):
        with self.assertRaises(SystemExit):
            self.told("20:00:01 line x, called among others: asked in some new way\n")


if __name__ == "__main__":
    unittest.main()
