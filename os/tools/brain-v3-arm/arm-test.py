#!/usr/bin/env python3
"""The B arm script maker's own tests: python3 -B -I os/tools/brain-v3-arm/arm-test.py"""

import hashlib
import importlib.util
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location("arm", os.path.join(HERE, "arm.py"))
arm = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(arm)

UNIT = """# A comment the script drops
[Unit]
Description=%s
[Service]
ExecStart=/opt/pai/%s/current/%s --bus-root /run/pai-bus
[Install]
WantedBy=pai.target
"""


class Fixture:
    """A small artifact and repo: two swapped programs, one added part, one tool."""

    def __init__(self):
        self.dir = tempfile.mkdtemp()
        self.artifact = os.path.join(self.dir, "artifact")
        self.root = os.path.join(self.dir, "repo")
        os.makedirs(self.artifact)
        os.makedirs(os.path.join(self.root, "os", "deploy", "product"))
        os.makedirs(os.path.join(self.root, "os", "crates", "mind"))
        sums = []
        for name in ("pai-world", "pai-voice", "pai-mind", "pai-bus", "pai-other"):
            data = ("binary " + name).encode()
            with open(os.path.join(self.artifact, name), "wb") as f:
                f.write(data)
            sums.append("%s  %s\n" % (hashlib.sha256(data).hexdigest(), name))
        with open(os.path.join(self.artifact, "SHA256SUMS"), "w") as f:
            f.writelines(sums)
        with open(os.path.join(self.artifact, "TREE"), "w") as f:
            f.write("ab" * 20 + "\n")
        for name in ("pai-world", "pai-voice"):
            self.unit(os.path.join("os", "deploy", "product"), name)
        self.unit(os.path.join("os", "crates", "mind"), "pai-mind")

    def unit(self, folder, name, text=None):
        part = name[len("pai-"):]
        with open(os.path.join(self.root, folder, name + ".service"), "w") as f:
            f.write(text if text is not None else UNIT % (name, part, name))

    def make(self, swap=("pai-world", "pai-voice"), new=("pai-mind",), tools=("pai-bus",)):
        return arm.make(self.artifact, self.root, list(swap), list(new), list(tools))

    def close(self):
        shutil.rmtree(self.dir)


class Made(unittest.TestCase):
    def setUp(self):
        self.f = Fixture()

    def tearDown(self):
        self.f.close()

    def test_the_script_names_the_set_and_parses(self):
        text = self.f.make()
        self.assertIn('SWAP="pai-world pai-voice"', text)
        self.assertIn('NEW="pai-mind"', text)
        self.assertIn('TOOLS="pai-bus"', text)
        self.assertIn("(DIR holds the four binaries from the artifact)", text)
        self.assertIn("from the artifact of tree " + "ab" * 20, text)
        self.assertNotRegex(text, r"@[A-Z]+@")
        path = os.path.join(self.f.dir, "barm-steps.sh")
        with open(path, "w") as f:
            f.write(text)
        subprocess.run(["sh", "-n", path], check=True)

    def test_each_sum_is_the_artifacts_and_only_the_set_is_pinned(self):
        text = self.f.make()
        for name in ("pai-world", "pai-voice", "pai-mind", "pai-bus"):
            digest = hashlib.sha256(("binary " + name).encode()).hexdigest()
            self.assertIn("%s  %s\n" % (digest, name), text)
        self.assertNotIn("pai-other", text)

    def test_an_added_unit_runs_from_the_trial_folder_without_comments(self):
        text = self.f.make()
        self.assertIn("cat > $U/pai-mind.service <<'UNIT'\n[Unit]", text)
        self.assertIn("ExecStart=/opt/pai-brain-trial/bin/pai-mind --bus-root /run/pai-bus\n", text)
        self.assertNotIn("/opt/pai/mind/current", text)
        self.assertNotIn("A comment the script drops", text)

    def test_b_drop_ins_sort_after_the_lamps_own(self):
        text = self.f.make()
        self.assertIn('> "$d/zz-b-arm.conf"', text)
        self.assertIn("zz-b-arm-mind.conf", text)
        self.assertIn("systemctl restart $NEW", text)


class Refused(unittest.TestCase):
    def setUp(self):
        self.f = Fixture()

    def tearDown(self):
        self.f.close()

    def refused(self, needle, **kwargs):
        with self.assertRaises(arm.Refused) as caught:
            self.f.make(**kwargs)
        self.assertIn(needle, str(caught.exception))

    def test_a_binary_that_does_not_match_its_sum(self):
        with open(os.path.join(self.f.artifact, "pai-mind"), "ab") as f:
            f.write(b"!")
        self.refused("pai-mind does not match")

    def test_a_binary_the_sums_do_not_list(self):
        self.f.unit(os.path.join("os", "deploy", "product"), "pai-gate")
        self.refused("pai-gate is not in the artifact's SHA256SUMS", new=("pai-mind", "pai-gate"))

    def test_a_listed_binary_that_is_absent(self):
        os.remove(os.path.join(self.f.artifact, "pai-bus"))
        self.refused("pai-bus is not in the artifact")

    def test_an_added_part_with_no_unit(self):
        self.refused("pai-other has no unit", new=("pai-mind", "pai-other"))

    def test_a_swapped_program_the_product_does_not_have(self):
        self.refused("pai-other has no unit", swap=("pai-world", "pai-other"))

    def test_a_unit_that_does_not_start_from_the_lamps_folder(self):
        self.f.unit(os.path.join("os", "crates", "mind"), "pai-mind",
                    "[Service]\nExecStart=/usr/bin/pai-mind\n")
        self.refused("does not start it from /opt/pai/<part>/current/")

    def test_a_unit_line_that_would_end_the_here_document(self):
        self.f.unit(os.path.join("os", "crates", "mind"), "pai-mind",
                    UNIT % ("pai-mind", "mind", "pai-mind") + "UNIT\n")
        self.refused("here-document")

    def test_a_name_that_is_not_a_program(self):
        self.refused("not a program's name", tools=("pai-bus; reboot",))

    def test_a_program_named_twice(self):
        self.refused("named twice", new=("pai-world",))


class TheRepo(unittest.TestCase):
    def test_the_default_set_has_its_units_here(self):
        """Every default swapped program has a product unit, and every added part a unit
        that starts it from the lamp's folder, so a unit change shows here first."""
        for name in arm.SWAP:
            arm.unit_file(arm.ROOT, name)
        for name in arm.NEW:
            self.assertIn("ExecStart=%s/%s" % (arm.BIN, name), arm.unit_text(arm.ROOT, name))

    def test_every_program_that_takes_the_minds_asks_runs_from_b(self):
        """A program whose code names pai-mind.service (a caller it admits) is swapped or
        added: today's build of it has no such caller and refuses every ask the mind makes,
        as pai-tasks did the mind's agent tasks (#11875)."""
        crates = os.path.join(arm.ROOT, "os", "crates")
        takers = set()
        for crate in sorted(os.listdir(crates)):
            if crate == "mind":
                continue
            for top, _, files in os.walk(os.path.join(crates, crate, "src")):
                for file in files:
                    if file.endswith(".rs"):
                        with open(os.path.join(top, file), encoding="utf-8") as f:
                            if '"pai-mind.service"' in f.read():
                                takers.add("pai-" + crate)
        self.assertIn("pai-actions", takers, "the search finds today's takers")
        self.assertEqual(sorted(takers - set(arm.SWAP + arm.NEW)), [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
