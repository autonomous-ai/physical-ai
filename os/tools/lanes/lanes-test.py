#!/usr/bin/env python3
"""Tests of the lanes check, on a made-up owners page and crate tree."""
import importlib.util
import io
import os
import tempfile
import unittest
from contextlib import redirect_stdout

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("lanes", os.path.join(HERE, "lanes.py"))
lanes = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lanes)

OWNERS = """# Who builds what

## The owners

| Programs | Team | Where to ask |
|---|---|---|
| `pai-voice`, `pai-name` | the voice team (the Vision lead) | #1 |
| the SDK, the virtual lamp (`pai-sim`), the bridge | the laptop team | #2 |
| `pai-mind`, `pai-learn`, the bus, the message types (`pai_msgs`) and the updater | the PM's builders | #3 |

## The rules

| not | a | row |
"""

CRATES = {
    "os/crates/voice": ('pai-voice', 'pai-voice'),
    "os/crates/name": ('pai-name', 'pai-name'),
    "os/crates/sim": ('pai-sim', 'pai-sim'),
    "os/crates/mind": ('pai-mind', 'pai-mind'),
    "os/crates/learn": ('pai-learn', 'pai-learn'),
    "os/crates/msgs": ('pai-msgs', None),
    "os/crates/bus": ('pai-bus', 'pai-bus'),
    "os/crates/update": ('pai-update', 'lamp-update'),
    "os/crates/cloud": ('pai-cloud', 'pai-cloud'),
    "sdk/bridge": ('lamp-bridge', 'pai-bridge'),
}


class Lanes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        repo = cls.dir.name
        for folder, (package, binary) in CRATES.items():
            os.makedirs(os.path.join(repo, folder))
            text = '[package]\nname = "%s"\n' % package
            if binary:
                text += '\n[[bin]]\nname = "%s"\npath = "src/main.rs"\n' % binary
            with open(os.path.join(repo, folder, "Cargo.toml"), "w") as manifest:
                manifest.write(text)
        os.makedirs(os.path.join(repo, "os", "docs"))
        cls.owners = os.path.join(repo, "os", "docs", "brain-v3-owners.md")
        with open(cls.owners, "w") as page:
            page.write(OWNERS)
        cls.root = os.path.join(repo, "os")
        cls.owned = lanes.owned_paths(cls.root, lanes.read_owners(OWNERS))

    @classmethod
    def tearDownClass(cls):
        cls.dir.cleanup()

    def run_check(self, paths, first_line):
        changed = os.path.join(self.dir.name, "changed.txt")
        with open(changed, "w") as out:
            out.write("\n".join(paths) + "\n")
        printed = io.StringIO()
        with redirect_stdout(printed):
            code = lanes.main(["--root", self.root, "--files", changed, "--first-line", first_line])
        return code, printed.getvalue()

    def test_the_table_gives_each_team_its_programs_and_plain_words(self):
        rows = lanes.read_owners(OWNERS)
        self.assertEqual([team for team, _, _ in rows], ["the voice team", "the laptop team", "the PM's builders"])
        self.assertEqual(rows[1][1], ["pai-sim"])
        self.assertEqual(rows[1][2], ["the SDK", "the bridge"])
        self.assertEqual(rows[2][1], ["pai-mind", "pai-learn", "pai_msgs"])
        self.assertEqual(rows[2][2], ["the bus", "the updater"])

    def test_files_go_to_the_program_whose_crate_or_unit_they_are(self):
        teams, unowned = lanes.lanes(
            [
                "os/crates/voice/src/main.rs",
                "os/deploy/product/pai-name.service",
                "os/crates/msgs/src/lib.rs",
                "os/crates/update/src/install.rs",
                "sdk/bridge/src/lib.rs",
                "sdk/python/x.py",
                "os/crates/cloud/src/reports.rs",
                "os/docs/learn.md",
            ],
            self.owned,
        )
        self.assertEqual(
            teams,
            {
                "the voice team": {"pai-voice", "pai-name"},
                "the PM's builders": {"pai_msgs", "the updater"},
                "the laptop team": {"the bridge", "the SDK"},
            },
        )
        # A crate no row names is listed, not counted; a doc is neither.
        self.assertEqual(unowned, ["os/crates/cloud/src/reports.rs"])

    def test_the_home_teams_own_programs_need_no_name(self):
        code, said = self.run_check(["os/crates/learn/src/lib.rs", "os/crates/bus/src/lib.rs"], "learn: a fix")
        self.assertEqual(code, 0, said)
        self.assertIn("nothing to name", said)

    def test_a_draft_into_another_teams_program_fails_until_its_first_line_names_the_team(self):
        paths = ["os/crates/learn/src/lib.rs", "os/crates/sim/src/main.rs"]
        code, said = self.run_check(paths, "sim: starts pai-learn")
        self.assertEqual(code, 1, said)
        self.assertIn('NOT NAMED: the first line does not name the laptop team; say "laptop team"', said)
        code, said = self.run_check(paths, "Touches the Laptop Team's pai-sim: one part")
        self.assertEqual(code, 0, said)

    def test_only_the_first_line_counts(self):
        code, said = self.run_check(["os/crates/voice/src/main.rs"], "voice: a fix\nfor the voice team")
        self.assertEqual(code, 1, said)

    def test_every_team_crossed_is_named(self):
        paths = ["os/crates/voice/src/main.rs", "os/crates/sim/src/main.rs"]
        code, said = self.run_check(paths, "the voice team's pai-voice")
        self.assertEqual(code, 1, said)
        self.assertNotIn("does not name the voice team", said)
        code, said = self.run_check(paths, "the voice team's pai-voice and the laptop team's pai-sim")
        self.assertEqual(code, 0, said)

    def test_a_page_with_no_table_is_wrong_use(self):
        with self.assertRaises(ValueError):
            lanes.read_owners("# no table here\n")


if __name__ == "__main__":
    unittest.main()
