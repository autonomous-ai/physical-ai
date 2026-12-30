import json, os, tempfile, unittest
from contextlib import redirect_stdout
import io

import no_new_word as n

BASE = 1_798_603_200_000


def ask(at, line, words):
    # As `pai-hear` sends it: `until_us` is where the last word ended, so asks with the same words have the same one.
    return {"at": BASE + at, "t": "hearing/line", "b": {"line": line, "since_name": True, "words": words, "until_us": 1_000_000 * len(words.split())}}


def over(at, line):
    return {"at": BASE + at, "t": "hearing/turn", "b": {"line": line, "state": "ended", "since_us": at * 1000}}


class NoNewWord(unittest.TestCase):
    def test_how_long_it_stood_still(self):
        rows = [ask(0, "x-1", "Hey Lamp a"), ask(2_000, "x-1", "Hey Lamp a b"), ask(4_000, "x-1", "Hey Lamp a b"), ask(9_000, "x-1", "Hey Lamp a b"), over(12_000, "x-1"), ask(13_000, "x-1", "Hey Lamp a b"),
                ask(0, "x-2", "Hey Lamp"), over(30_000, "x-2"),                                               # asked once: nobody knows what the reader had
                ask(0, "x-3", "Hey Lamp"), ask(6_000, "x-3", "Hey Lamp c"), ask(7_000, "x-3", "Hey Lamp c"), over(8_000, "x-3"),
                ask(0, "x-4", "Hey Lamp"), ask(0, "x-4", "Hey Lamp"), ask(9_000, "x-4", "Hey Lamp")]            # one message in two files, one ask more, and no end
        found = {one["line"]: (one["asked"], one["same"], one["still"]) for one in n.stood(sorted(rows, key=lambda row: row["at"]))}
        self.assertEqual(found, {"x-1": (4, 2, 10_000), "x-2": (1, 0, 0), "x-3": (3, 1, 2_000), "x-4": (2, 1, 9_000)})

    def test_it_reads_a_run_and_prints_no_word(self):
        rows = [ask(0, "x-1", "Hey Lamp secret"), ask(9_000, "x-1", "Hey Lamp secret"), over(12_000, "x-1")]
        with tempfile.TemporaryDirectory() as folder:
            with open(os.path.join(folder, "bus.jsonl"), "w") as out:
                out.write("".join(json.dumps(row) + "\n" for row in rows))
            told = io.StringIO()
            with redirect_stdout(told):
                n.main([folder])
            text = told.getvalue()
            self.assertIn("1 lines asked about whose words they are, 2 times in all, 1 of them with the same words", text)
            self.assertIn("stood still for 5 s and more: 1, three or fewer: LEFT ALONE", text)
            self.assertIn("| 2 | 1 | 12.0 | 12.0 | 3 |", text)
            self.assertNotIn("secret", text)
            with self.assertRaises(SystemExit):
                n.main([folder, "--from", "03:00", "--to", "03:01"])


if __name__ == "__main__":
    unittest.main()
