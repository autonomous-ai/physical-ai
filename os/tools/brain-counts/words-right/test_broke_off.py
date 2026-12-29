import io, json, os, tempfile, unittest
from contextlib import redirect_stdout

import broke_off as b


class Broke(unittest.TestCase):
    def test_a_line_that_was_asked_about_no_more(self):
        base = 1_798_000_000_000
        line = lambda at, name, words, **more: json.dumps({"header": {"topic": "hearing/line", "at_unix_ms": base + at}, "payload": {"line": name, "words": words, **more}})
        rows = [line(1_000, "run-a", "x " * 8), line(1_100, "run-a", "y " * 7, since_name=True), line(9_000, "run-a", "x " * 30), line(10_100, "run-a", "x " * 30, final=True), line(11_000, "run-a", "y", final=True, again="better"),
                line(21_000, "run-b", "y " * 7, since_name=True), line(21_500, "run-b", "x " * 7, final=True), line(31_000, "run-c", "x", final=True)]
        with tempfile.TemporaryDirectory() as folder:
            open(os.path.join(folder, "bus.jsonl"), "w").write("\n".join(rows))
            for stamp in (f"{(base + 2_100) / 1000:.3f}", b.datetime.datetime.fromtimestamp((base + 2_100) / 1000).astimezone().isoformat()):
                open(os.path.join(folder, "ear"), "w").write(f"{stamp} lamp pai-hear[1]: pai-hear: line run-a: what followed the lamp's name isn't heard\n")
                told = io.StringIO()
                with redirect_stdout(told):
                    b.main(folder, [os.path.join(folder, "ear")])
                self.assertIn("3 lines; in 2 it was asked whose the words are; 1 readings broke off, in 1 lines, 1 of them here", told.getvalue())
                self.assertRegex(told.getvalue(), r"\| run-a \| \S+ \| 1 \| 9\.0 \| 22 \| 8\.0 \|")
                self.assertRegex(told.getvalue(), r"\| run-b \| \S+ \| 1 \| 0\.5 \| 0 \| - \|")
            open(os.path.join(folder, "ear"), "w").write("Dec 29 lamp pai-hear[1]: x\n")
            with self.assertRaises(SystemExit):
                b.main(folder, [os.path.join(folder, "ear")])


if __name__ == "__main__":
    unittest.main()
