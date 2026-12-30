"""Synthetic source lists and two independent readings, with no film download."""
import contextlib
import hashlib
import io
import json
import os
import tempfile
import unittest
from pathlib import Path

import truth


class TruthTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / "source.jsonl"
        self.row = dict(film="counter", url="https://example.org/demo.mp4",
                        sha256=hashlib.sha256(b"test").hexdigest(), license="CC0",
                        from_s=150, to_s=165, by="one", second="two")
        self.write(self.row)
        self.a, self.b = self.root / "first", self.root / "second"
        for folder in (self.a, self.b):
            folder.mkdir()
            self.put(folder, "")

    def write(self, *rows):
        self.source.write_text("".join(json.dumps(r) + "\n" for r in rows))

    def put(self, folder, text):
        (folder / "counter.csv").write_text("from,until,kind,words,act,what\n" + text)

    def run_check(self, *extra):
        with contextlib.redirect_stdout(io.StringIO()) as out, contextlib.redirect_stderr(io.StringIO()) as err:
            code = truth.main([str(self.source), "--sheets", str(self.a), "--second", str(self.b), *extra])
        return code, out.getvalue() + err.getvalue()

    def test_header_only_is_quiet(self):
        code, text = self.run_check()
        self.assertEqual(code, 0)
        self.assertIn("1 quiet", text)

    def test_absent_is_not_quiet(self):
        (self.a / "counter.csv").unlink()
        code, text = self.run_check()
        self.assertEqual(code, 1)
        self.assertIn("0 quiet", text)

    def test_source_seconds_are_not_clip_seconds(self):
        for at in ("150", "15", "NaN", "-1"):
            self.put(self.a, f"{at},,came,,no,a person comes\n")
            self.assertIn("1 invalid", self.run_check()[1])

    def test_two_independent_readings(self):
        self.put(self.a, '1.2,3,new,mug|cup,no,"a mug, white"\n')
        self.put(self.b, "2.2,4,new,cup,no,a cup\n")
        self.assertEqual(self.run_check()[0], 0)
        self.put(self.b, "2.3,4,new,cup,yes,a cup\n")
        self.assertIn("timing, act", self.run_check()[1])

    def test_one_moment_cannot_answer_two(self):
        row = "3,,smiles,,either,a smile\n"
        self.put(self.a, row * 2)
        self.put(self.b, row)
        self.assertIn("first only", self.run_check()[1])
        self.put(self.a, "")
        self.assertIn("second only", self.run_check()[1])

    def test_end_and_object(self):
        self.put(self.a, "1,,new,mug,no,a mug\n")
        self.put(self.b, "1,3,new,book,no,a book\n")
        self.assertIn("timing, words", self.run_check()[1])

    def test_local_source_bytes(self):
        f = self.root / "counter.mp4"
        f.write_bytes(b"test")
        self.assertEqual(self.run_check("--media", str(self.root))[0], 0)
        f.write_bytes(b"other")
        self.assertIn("source bytes differ", self.run_check("--media", str(self.root))[1])

    def test_same_sheet_is_not_a_second_reading(self):
        self.assertIn("same file", self.run_check("--second", str(self.a))[1])
        other = self.b / "counter.csv"
        other.unlink()
        other.symlink_to(self.a / "counter.csv")
        self.assertIn("same file", self.run_check()[1])
        other.unlink()
        os.link(self.a / "counter.csv", other)
        self.assertIn("same file", self.run_check()[1])

    def test_extra_sheet_in_either_folder(self):
        for folder in (self.a, self.b):
            extra = folder / "unknown.csv"
            extra.write_text("from,until,kind,words,act,what\n")
            code, text = self.run_check()
            self.assertEqual(code, 1)
            self.assertIn("no matching source", text)
            extra.unlink()

    def test_comparison_requires_the_second_name(self):
        row = self.row.copy()
        del row["second"]
        self.write(row)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(truth.main([str(self.source), "--sheets", str(self.a)]), 0)
        self.assertIn("second reviewer", self.run_check()[1])
        for value in ("", "  ", None):
            self.write(dict(row, second=value))
            self.assertIn("second reviewer", self.run_check()[1])

    def test_wrong_source(self):
        for change in (dict(sha256="x"), dict(film="../a"), dict(license=""),
                       dict(from_s=160), dict(to_s=211), dict(url="file:///a"),
                       dict(second="one"), dict(second=" One "), dict(by=" "), dict(second=1), dict(to_s=float("inf"))):
            self.write(dict(self.row, **change))
            with self.subTest(change=change), self.assertRaises(ValueError):
                truth.sources([self.source])

    def test_duplicate_name_or_cut(self):
        for change in (dict(film="duplicate"), dict(from_s=151)):
            self.write(self.row, dict(self.row, **change))
            with self.assertRaises(ValueError):
                truth.sources([self.source])

    def test_other_cut_of_same_source(self):
        self.write(self.row, dict(self.row, film="other", from_s=180, to_s=205))
        self.assertEqual(len(truth.sources([self.source])), 2)


if __name__ == "__main__":
    unittest.main()
