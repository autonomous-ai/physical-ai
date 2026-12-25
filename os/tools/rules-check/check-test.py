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

    def test_listing_a_rule_the_base_had_as_a_judgment_passes(self):
        self.assertEqual(self.run_check(self.row("thought/lib.rs EVERY\tjudgment\tthe 24 Dec audit\n"))[0], 0)

    def test_the_same_name_in_another_file_is_another_rule(self):
        files = self.row("thought/lib.rs EVERY\tplumbing\tx\n") | {
            "os/crates/thought/src/other.rs": "const EVERY: Duration = Duration::from_secs(3);\n"}
        code, out = self.run_check(files)
        self.assertEqual(code, 1)
        self.assertIn("thought/other.rs EVERY", out)

    def test_the_same_name_in_another_type_of_the_file_is_another_rule(self):
        one = "impl %s {\n    /// Its period.\n    pub const EVERY: Duration = Duration::from_secs(%d);\n\n    fn f() {}\n}\n"
        files = {"os/crates/msgs/src/lib.rs": one % ("Posture", 1)} | self.row("msgs/lib.rs Posture::EVERY\tplumbing\tx\n", "msgs")
        self.assertEqual(self.run_check(files)[0], 0)
        code, out = self.run_check({"os/crates/msgs/src/lib.rs": one % ("Posture", 1) + one % ("Named<'a> for Look", 1)})
        self.assertEqual(code, 1)
        self.assertIn("msgs/lib.rs Look::EVERY", out)
        self.assertNotIn("FAIL msgs/lib.rs Posture::EVERY", out)

    def test_a_word_list_built_on_first_use_is_found(self):
        for kind in ("LazyLock<Vec<&str>>", "std::sync::LazyLock<HashSet<&'static str>>", "OnceLock<BTreeMap<String, u32>>"):
            code, out = self.run_check({"os/crates/call/src/lib.rs": f"static WORDS: {kind} = make();\n"})
            self.assertEqual(code, 1, kind)
            self.assertIn("call/lib.rs WORDS", out)
        code, _ = self.run_check({"os/crates/call/src/lib.rs": "static SENDER: OnceLock<Sender> = OnceLock::new();\n"})
        self.assertEqual(code, 0)

    def test_a_moved_rule_is_not_new(self):
        code, _ = self.run_check({"os/crates/thought/src/lib.rs": "mod moved;\n", "os/crates/thought/src/moved.rs": self.lib})
        self.assertEqual(code, 0)

    def test_the_same_name_gone_elsewhere_with_another_value_hides_nothing(self):
        code, out = self.run_check({"os/crates/thought/src/lib.rs": "fn f() {}\n",
                                    "os/crates/mind/src/lib.rs": "const EVERY: u64 = 3;\n"})
        self.assertEqual(code, 1)
        self.assertIn("mind/lib.rs EVERY", out)

    def test_a_list_on_several_lines_is_compared_whole(self):
        words = "const NAMES: &[&str] = &[\n    %s\n];\n"
        self.git("checkout", "-q", "base")
        self.commit({"os/crates/thought/src/names.rs": words % '"lamp", "lamb",'})
        self.git("checkout", "-q", "-B", "change")
        code, _ = self.run_check({"os/crates/thought/src/names.rs": "\n", "os/crates/mind/src/a.rs": words % '"lamp",\n    "lamb",'})
        self.assertEqual(code, 0)
        code, out = self.run_check({"os/crates/mind/src/a.rs": words % '"lamp", "lamb", "lam",'})
        self.assertEqual(code, 1)
        self.assertIn("mind/a.rs NAMES", out)

    def test_a_quote_mark_as_a_character_hides_no_prompt(self):
        for before in ("fn q(c: char) -> bool { c == '\"' }\n", "fn q(c: u8) -> bool { c == b'\"' }\n",
                       "fn q(c: char) -> bool { c == '\\'' || c == '\"' }\n", "fn f() {} // the \" mark\n",
                       "fn f<'a>(x: &'a str) -> &'a str { x }\n", 'const R: &str = r#"a " b"#;\n'):
            code, out = self.run_check({"os/crates/thought/src/say.rs": before +
                                        'const SAY: &str = "Never say the name twice today.";\n'})
            self.assertEqual(code, 1, before)
            self.assertIn("thought/say.rs Never say the name twice today.", out)

    def test_a_raw_strings_never_line_is_found(self):
        code, _ = self.run_check({"os/crates/mind/src/say.rs": 'const SAY: &str = r#"Never say "hello" twice today."#;\n'})
        self.assertEqual(code, 1)

    def test_a_test_only_field_argument_or_arm_hides_no_code_after_it(self):
        for item in ("struct S {\n    #[cfg(test)]\n    seen: u64,\n    kept: u64,\n}\n",
                     "struct S {\n    #[cfg(test)]\n    // what a test reads\n    seen: u64,\n}\n",
                     "fn f(\n    #[cfg(test)] seen: u64,\n    kept: u64,\n) {\n}\n",
                     "fn f() {\n    g(\n        #[cfg(test)]\n        seen(\n            1,\n        ),\n        2,\n    );\n}\n",
                     "fn f() {\n    match x {\n        #[cfg(test)]\n        A => 1,\n        B => 2,\n    }\n}\n"):
            code, out = self.run_check({"os/crates/thought/src/s.rs": item + "const LONGEST: u64 = 4;\n"})
            self.assertEqual(code, 1, item)
            self.assertIn("thought/s.rs LONGEST", out)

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

    def test_it_finds_the_same_from_a_folder_inside(self):
        self.commit({"os/crates/thought/src/lib.rs": self.lib + "const QUIET_US: u64 = 15_000_000;\n"})
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(check.main(["--base", "base", "--repo", self.dir.name + "/os"]), 1)

    def test_a_bad_register_is_an_error(self):
        for text in ("thought/lib.rs EVERY\tplumbing\n", "thought/lib.rs EVERY\tmaybe\tx\n", "mind/lib.rs A\tsafety\tx\n",
                     "thought/lib.rs B\tsafety\tx\nthought/lib.rs A\tsafety\tx\n"):
            self.assertEqual(self.run_check(self.row(text))[0], 2, text)

    def test_the_real_register_reads(self):
        for path in sorted((HERE / "register").glob("*.tsv")):
            check.parse(path.stem, path.read_text())


if __name__ == "__main__":
    unittest.main()
