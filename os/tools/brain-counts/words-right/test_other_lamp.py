import io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import live_late, why_not_asked
from other_lamp import is_its, its_lines
from test_live_late import line


class Other(unittest.TestCase):
    def test_its_sentences_and_nobody_elses(self):
        for words in ("Sorry, my thoughts are slow just now. Ask me again in a moment.", "sorry I couldn’t answer that", "thoughts are slow just now"):
            self.assertTrue(is_its(words), words)
        for words in ("Hey Lamp, what time is it?", "In a moment.", "Can you ask Peter to answer the phone?", "Sorry, I dropped the red cup.", "", None):
            self.assertFalse(is_its(words), words)

    def test_the_last_words_of_a_line_count(self):
        row = lambda name, words: {"t": "hearing/line", "b": {"line": name, "words": words}}
        self.assertEqual(its_lines([row("a", "Sorry"), row("a", "Sorry, the red cup is broken"), row("b", "Sorry"), row("b", "Sorry, ask me again")]), {"b"})

    def test_both_counts_leave_them_out(self):
        rows = line("x-1", 0, 300, 900) + line("x-2", 10_000, None, 2_400) + line("x-3", 90_000, None, 1_800)
        for row in rows:
            if row["payload"]["line"] == "x-2" and "words" in row["payload"]:
                row["payload"]["words"] = "Ask me again in a moment"
        with tempfile.TemporaryDirectory() as folder:
            run, journal = os.path.join(folder, "run"), os.path.join(folder, "journal.txt")
            os.mkdir(run)
            with open(os.path.join(run, "bus.jsonl"), "w") as out:
                out.writelines(json.dumps(one) + "\n" for one in rows)
            with open(journal, "w") as out:
                out.write("Dec 30 10:00:01 lamp pai-hear[1]: line x-2: no last words in time\n")
            told = io.StringIO()
            with redirect_stdout(told):
                live_late.main([run, "--journal", journal, "--without-the-other-lamp"])
            self.assertIn("left out, 1 lines of the other lamp's by their words\n2 lines heard live", told.getvalue())
            self.assertIn("| not in time | 0 | 0 |", told.getvalue())
            with self.assertRaises(SystemExit):
                why_not_asked.main([journal, "--without-the-other-lamp"])


if __name__ == "__main__":
    unittest.main()
