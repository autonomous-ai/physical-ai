#!/usr/bin/env python3
"""calls.py over small made-up histories: python3 calls_test.py"""
import os, subprocess, sys, tempfile, unittest

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "calls.py")
ONE, TWO = "os/crates/mind/src/lib.rs", "os/crates/mind/src/other.rs"
ROOM = "impl Room {\n    fn is_there(&self, now: u64) -> bool {\n        now > 1\n    }\n}\n"
WIDER = ROOM.replace("now: u64", "gave_way: bool, now: u64")
KEPT = "struct Kept {\n    say: String,\n    again: u32,\n}\n"
MARKED = KEPT.replace("    again: u32,\n", "    again: u32,\n    /// Told, twice.\n    #[allow(dead_code)]\n    gave_way: bool,\n")
NOTHING = "// nothing yet\n"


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

    def tree(self, one, two):
        for path, text in ((ONE, one), (TWO, two)):
            os.makedirs(os.path.join(self.folder.name, os.path.dirname(path)), exist_ok=True)
            with open(os.path.join(self.folder.name, path), "w") as file:
                file.write(text)
        self.git("add", "-A")
        return self.git("write-tree")

    def joined(self, base, first, second, merge):
        """The answer for a merge of these two files, by its hash and as a stretch."""
        root = self.git("commit-tree", self.tree(*base), "-m", "base")
        sides = [self.git("commit-tree", self.tree(*its), "-p", root, "-m", "side") for its in (first, second)]
        merged = self.git("commit-tree", self.tree(*merge), "-p", sides[0], "-p", sides[1], "-m", "join")
        told = [self.run_on(merged), self.run_on(f"{root}..{merged}")]
        self.assertEqual(*told)
        return told[0]

    def run_on(self, *args):
        done = subprocess.run((sys.executable, "-B", TOOL, *args), cwd=self.folder.name, capture_output=True, text=True)
        return done.returncode, done.stdout + done.stderr

    def one_side_each(self, before, after, use):
        """One side changes the first file, the other brings `use` in the second."""
        return self.joined((before, NOTHING), (after, NOTHING), (before, use), (after, use))

    def test_a_call_of_the_old_form(self):
        code, said = self.one_side_each(ROOM, WIDER, "fn ask(room: &Room) -> bool {\n    room.is_there(5)\n}\n")
        self.assertEqual(code, 1, said)
        self.assertIn(f"{TWO}:2: `is_there` is called with 1, and takes 2", said)

    def test_a_call_that_names_its_type(self):
        for use, code in (("Room::is_there(room, 5)", 1), ("Room::is_there(room, true, 5)", 0)):
            got, said = self.one_side_each(ROOM, WIDER, f"fn ask(room: &Room) -> bool {{\n    {use}\n}}\n")
            self.assertEqual(got, code, said)

    def test_a_call_of_the_new_form(self):
        code, said = self.one_side_each(ROOM, WIDER, 'fn ask(room: &Room) -> bool {\n    // is_there(5)\n    room.is_there("a, b" == ",", f(1, 2),)\n}\n')
        self.assertEqual(code, 0, said)
        self.assertIn("1 merges, 0 to look at.", said)

    def test_a_struct_without_its_new_field(self):
        code, said = self.one_side_each(KEPT, MARKED, "fn keep(say: String) -> Kept {\n    Kept {\n        say,\n        again: 0,\n    }\n}\n")
        self.assertEqual(code, 1, said)
        self.assertIn(f"{TWO}:2: `Kept` is filled in without `gave_way`", said)

    def test_a_struct_that_leaves_the_rest_open(self):
        for use in ("fn keep(old: Kept) -> Kept {\n    Kept { again: 0, ..old }\n}\n", "fn see(Kept { say, .. }: Kept) -> String {\n    say\n}\n"):
            code, said = self.one_side_each(KEPT, MARKED, use)
            self.assertEqual(code, 0, said)

    def test_what_a_side_has_by_itself_is_not_told(self):
        wrong = "fn ask(room: &Room) -> bool {\n    room.is_there()\n}\n"
        code, said = self.joined((ROOM, NOTHING), (ROOM + "// one\n", wrong), (ROOM, "// two\n"), (ROOM + "// one\n", wrong))
        self.assertEqual(code, 0, said)

    def test_a_closure_of_the_same_name(self):
        code, said = self.one_side_each(NOTHING, "fn lit(on: bool, level: u8) {}\n", "fn see() {\n    let lit = |n: u32| n;\n    lit(3);\n}\n")
        self.assertEqual(code, 0, said)

    def test_a_message_of_another_crate_without_its_new_field(self):
        """30 December 2026: a list's entry got two fields in `pai-msgs`, and a test in `pai-skills` filled one in by hand."""
        def tree(message, use):
            path = os.path.join(self.folder.name, "os/crates/msgs/src/lib.rs")
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w") as file:
                file.write("pub " + message)
            return self.tree(use, NOTHING)
        for use, code in (("fn keep() {\n    see(pai_msgs::Kept {\n        say,\n        again: 0,\n    });\n}\n", 1), ("struct Kept {\n    say: u8,\n}\nfn keep() {\n    see(Kept { say });\n}\n", 0)):
            root = self.git("commit-tree", tree(KEPT, NOTHING), "-m", "base")
            wider = self.git("commit-tree", tree(MARKED, NOTHING), "-p", root, "-m", "side")
            uses = self.git("commit-tree", tree(KEPT, use), "-p", root, "-m", "side")
            got, said = self.run_on(self.git("commit-tree", tree(MARKED, use), "-p", wider, "-p", uses, "-m", "join"))
            self.assertEqual(got, code, said)
            self.assertEqual("`Kept` is filled in without `gave_way`" in said, code == 1, said)

    def test_what_is_no_merge(self):
        code, said = self.run_on(self.git("commit-tree", self.tree(ROOM, NOTHING), "-m", "alone"))
        self.assertEqual(code, 2, said)


if __name__ == "__main__":
    unittest.main()
