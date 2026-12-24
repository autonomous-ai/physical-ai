#!/usr/bin/env python3
"""rules-check's own tests: a small repo of its own, a base commit and a change."""
import contextlib
import importlib.util
import io
import pathlib
import subprocess
import tempfile
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("rules_check", HERE / "check.py")
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

BASE = {
    "os/crates/thought/src/lib.rs": 'pub const EVERY: Duration = Duration::from_secs(10);\nconst TOPIC: &str = "a/b";\n',
    "os/deploy/robots/lamp/thought/record.md": "Write one short note.\n",
}


class Change(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.git("init", "-q", "-b", "base")
        self.commit(BASE)
        self.git("checkout", "-q", "-b", "change")

    def git(self, *args):
        subprocess.run(["git", "-C", self.dir.name, "-c", "user.name=t", "-c", "user.email=t@t", "-c",
                        "commit.gpgsign=false", *args], check=True, capture_output=True)

    def commit(self, files):
        for name, text in files.items():
            path = pathlib.Path(self.dir.name) / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        self.git("add", ".")
        self.git("commit", "-q", "-m", "x")

    def run_check(self, files):
        self.commit(files)
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = check.main(["--base", "base", "--repo", self.dir.name])
        return code, out.getvalue()

    def row(self, text, name="thought"):
        return {f"os/tools/rules-check/register/{name}.tsv": text}

    lib = BASE["os/crates/thought/src/lib.rs"]

    def test_a_change_with_no_rule_passes(self):
        code, _ = self.run_check({"os/crates/thought/src/lib.rs": self.lib + 'const NEXT: &str = "c/d";\nfn f() {}\n'})
        self.assertEqual(code, 0)

    def test_a_new_number_fails_until_it_has_a_row(self):
        new = {"os/crates/thought/src/lib.rs": self.lib + "const QUIET_US: u64 = 15_000_000;\n"}
        code, out = self.run_check(new)
        self.assertEqual(code, 1)
        self.assertIn("thought/lib.rs QUIET_US\tKIND\tWHY", out)
        code, _ = self.run_check(self.row("thought/lib.rs QUIET_US\tplumbing\tthe bus call's timeout\n"))
        self.assertEqual(code, 0)

    def test_a_new_judgment_needs_the_ruling(self):
        new = {"os/crates/thought/src/lib.rs": self.lib + 'const STOPS: &[&str] = &["stop"];\n'}
        code, out = self.run_check(new | self.row("thought/lib.rs STOPS\tjudgment\tone scene failed\n"))
        self.assertEqual(code, 1)
        self.assertIn("a new judgment", out)
        code, _ = self.run_check(self.row("thought/lib.rs STOPS\tjudgment\truled c8019821252\n"))
        self.assertEqual(code, 0)

    def test_a_plumbing_row_turned_judgment_is_new_too(self):
        self.git("checkout", "-q", "base")
        self.commit(self.row("thought/lib.rs EVERY\tplumbing\tx\n"))
        self.git("checkout", "-q", "-B", "change")
        self.assertEqual(self.run_check(self.row("thought/lib.rs EVERY\tjudgment\tx\n"))[0], 1)

    def test_the_audits_judgments_pass(self):
        self.git("checkout", "-q", "base")
        self.commit(self.row("thought/lib.rs EVERY\tjudgment\tthe 24 Dec audit\n"))
        self.git("checkout", "-q", "-B", "change")
        self.assertEqual(self.run_check({"os/crates/thought/src/new.rs": "fn g() {}\n"})[0], 0)

    def test_the_same_name_in_another_file_is_another_rule(self):
        files = self.row("thought/lib.rs EVERY\tplumbing\tx\n") | {
            "os/crates/thought/src/other.rs": "const EVERY: Duration = Duration::from_secs(3);\n"}
        code, out = self.run_check(files)
        self.assertEqual(code, 1)
        self.assertIn("thought/other.rs EVERY", out)

    def test_a_moved_rule_is_not_new(self):
        code, _ = self.run_check({"os/crates/thought/src/lib.rs": "mod moved;\n", "os/crates/thought/src/moved.rs": self.lib})
        self.assertEqual(code, 0)

    def test_a_changed_value_is_a_note(self):
        code, out = self.run_check({"os/crates/thought/src/lib.rs": self.lib.replace("(10)", "(20)")})
        self.assertEqual(code, 0)
        self.assertIn("note: thought/lib.rs EVERY changed", out)

    def test_a_bare_time_fails(self):
        code, out = self.run_check({"os/crates/thought/src/lib.rs": self.lib + "fn f() { wait(Duration::from_millis(250)); }\n"})
        self.assertEqual(code, 1)
        self.assertIn("a bare Duration::from_millis(250)", out)

    def test_tests_and_comments_are_left_out(self):
        code, _ = self.run_check({"os/crates/thought/src/lib.rs": self.lib + (
            "// wait(Duration::from_secs(9))\n#[cfg(test)]\nmod tests {\n    const N: u64 = 4;\n}\nfn after() {}\n"),
            "os/crates/thought/src/tests.rs": "const N: u64 = 4;\n", "os/crates/sim/src/lib.rs": "const N: u64 = 4;\n"})
        self.assertEqual(code, 0)

    def test_code_after_the_tests_is_still_read(self):
        code, _ = self.run_check({"os/crates/thought/src/lib.rs": self.lib + (
            "#[cfg(test)]\nmod tests {\n    fn t() {}\n}\nconst N: u64 = 4;\n")})
        self.assertEqual(code, 1)

    def test_a_prompts_never_line_fails_and_rewrapping_does_not(self):
        code, out = self.run_check({"os/deploy/robots/lamp/thought/record.md": "Write one short note. Never say you're back.\n"})
        self.assertEqual(code, 1)
        self.assertIn("prompts/record.md Never say you're back.", out)
        self.git("branch", "-f", "base")
        self.assertEqual(self.run_check({"os/deploy/robots/lamp/thought/record.md": "Write one short note. Never\nsay you're back.\n"})[0], 0)

    def test_a_bad_register_is_an_error(self):
        for text in ("thought/lib.rs EVERY\tplumbing\n", "thought/lib.rs EVERY\tmaybe\tx\n", "mind/lib.rs A\tsafety\tx\n",
                     "thought/lib.rs B\tsafety\tx\nthought/lib.rs A\tsafety\tx\n"):
            self.assertEqual(self.run_check(self.row(text))[0], 2, text)

    def test_the_real_register_reads(self):
        for path in sorted((HERE / "register").glob("*.tsv")):
            check.parse(path.stem, path.read_text())


if __name__ == "__main__":
    unittest.main()
