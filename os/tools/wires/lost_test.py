#!/usr/bin/env python3
"""lost.py over small made-up histories: python3 lost_test.py"""
import os, subprocess, sys, tempfile, unittest

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "lost.py")
MSGS, USES = "os/crates/msgs/src/lib.rs", "os/crates/mind/src/lib.rs"


def message(*fields):
    return "pub struct Told {\n" + "".join(f"    pub {field}: u8,\n" for field in fields) + "}\n"


def uses(*fields):
    return "fn use_them(told: Told) {\n" + "".join(f"    see(told.{field});\n" for field in fields) + "}\n"


class Merged(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.git("init", "-q")
        for name, value in (("user.name", "t"), ("user.email", "t@example.com"), ("commit.gpgsign", "false")):
            self.git("config", name, value)

    def tearDown(self):
        self.folder.cleanup()

    def git(self, *args):
        return subprocess.run(("git", *args), cwd=self.folder.name, check=True, capture_output=True, text=True).stdout.strip()

    def tree(self, fields):
        for path, text in ((MSGS, message(*fields)), (USES, uses(*fields))):
            os.makedirs(os.path.join(self.folder.name, os.path.dirname(path)), exist_ok=True)
            with open(os.path.join(self.folder.name, path), "w") as file:
                file.write(text)
        self.git("add", "-A")
        return self.git("write-tree")

    def joined(self, base, first, second, merge):
        """The answer for a merge of these fields, made by hand, however git would have joined them."""
        root = self.git("commit-tree", self.tree(base), "-m", "base")
        sides = [self.git("commit-tree", self.tree(fields), "-p", root, "-m", "side") for fields in (first, second)]
        merged = self.git("commit-tree", self.tree(merge), "-p", sides[0], "-p", sides[1], "-m", "join")
        return self.run_on(merged), self.run_on(f"{root}..{merged}")

    def run_on(self, *args):
        done = subprocess.run((sys.executable, "-B", TOOL, *args), cwd=self.folder.name, capture_output=True, text=True)
        return done.returncode, done.stdout + done.stderr

    def test_both_sides_kept(self):
        for code, said in self.joined(["old"], ["old", "mine"], ["old", "yours"], ["old", "mine", "yours"]):
            self.assertEqual(code, 0, said)
            self.assertIn("1 merges, 0 to look at.", said)

    def test_one_side_left_out(self):
        for code, said in self.joined(["old"], ["old", "mine"], ["old", "yours"], ["old", "mine"]):
            self.assertEqual(code, 1, said)
            self.assertIn("lost: mind `yours`, had by the second", said)
            self.assertNotIn("`mine`", said)

    def test_what_both_had_all_along(self):
        for code, said in self.joined(["old", "new"], ["old", "new"], ["old", "new", "yours"], ["new", "yours"]):
            self.assertEqual(code, 1, said)
            self.assertIn("lost: mind `old`, had by both", said)

    def test_taken_out_on_purpose(self):
        for code, said in self.joined(["old", "new"], ["new"], ["old", "new", "yours"], ["new", "yours"]):
            self.assertEqual(code, 0, said)

    def test_taken_out_and_back_again(self):
        for code, said in self.joined(["old", "new"], ["new"], ["old", "new", "yours"], ["old", "new", "yours"]):
            self.assertEqual(code, 1, said)
            self.assertIn("came back: mind `old`, taken out by the first", said)

    def test_no_merge_is_no_clean_answer(self):
        self.git("commit", "-qm", "alone", "--allow-empty")
        code, said = self.run_on("HEAD")
        self.assertNotEqual(code, 0, said)
        self.assertNotIn("0 to look at", said)


if __name__ == "__main__":
    unittest.main()
