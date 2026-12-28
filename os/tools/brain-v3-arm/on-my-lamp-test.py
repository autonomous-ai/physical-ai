"""Run locally with python3 -IB on-my-lamp-test.py. No network, sudo or motor."""
import contextlib
import hashlib
import io
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lamp_side as lamp
import on_my_lamp as host


def build(sha, run):
    return dict(head_repository={"full_name": host.REPO}, event="push", conclusion="success",
                head_sha=sha, id=run)


class Home(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.parts = self.root / "opt"
        self.parts.mkdir()
        for name in ("MARK", "STATE", "MASK", "TRIAL", "BACKUP", "OLD", "VOICE", "GATE"):
            change = patch.object(lamp, name, self.root / name / name)
            change.start()
            self.addCleanup(change.stop)
        change = patch.object(lamp, "PARTS", self.parts)
        change.start()
        self.addCleanup(change.stop)

    def test_exact_tested_head_or_nothing(self):
        runs = [build("older", 3), dict(build("tip", 4), event="pull_request"),
                dict(build("tip", 5), head_repository={"full_name": "other/repo"})]
        self.assertEqual(list(host.choices(host.TESTED, ["tip", "older"], runs)), [])
        self.assertEqual(list(host.choices(host.NEWEST, ["tip", "older"], runs)), [("older", 3)])

    def test_merge_parent_beats_more_recent_rerun_of_older_build(self):
        def git(*args):
            if args[0] == "rev-list":
                self.assertNotIn("--first-parent", args)
                return "merge\nsecond\nfirst"
            return "merge"
        runs = [build("first", 12), build("second", 8)]
        items = [{"name": "lampos-arm64-second", "expired": False}]
        with patch.object(host, "git", side_effect=git), patch.object(subprocess, "check_output",
                side_effect=[json.dumps({"workflow_runs": runs}), json.dumps({"artifacts": items})]):
            self.assertEqual(host.select(host.NEWEST), ("second", 8))

    def test_saying_no_never_connects(self):
        with patch.object(host, "select", return_value=("a" * 40, 25)) as select, \
                patch.object(host, "remote") as remote, patch("builtins.input", return_value=""), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            host.main(["on", "lamp-7071"])
            select.assert_called_once_with(host.TESTED)
            self.assertEqual(len(out.getvalue().splitlines()), 4)  # three lines then No change
            host.main(["back", "lamp-7071"])
            remote.assert_not_called()

    def test_cannot_take_body(self):
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            host.main(["on", "lamp-7071", "--take", "pai-body"])

    def test_only_a_matching_model_counts(self):
        model = self.parts / "file"
        model.write_bytes(b"old")
        sha = hashlib.sha256(b"new").hexdigest()
        wanted = [sha + " other/current/file"]
        self.assertEqual(lamp.inventory(wanted), [])
        model.write_bytes(b"new")
        self.assertEqual(lamp.inventory(wanted), [sha])

    def test_bad_transfer_never_replaces_a_staged_build(self):
        slot = lamp.TRIAL / "home"
        slot.mkdir(parents=True)
        (slot / "build.json").write_text("{}")
        with patch.object(sys, "stdin") as stream, self.assertRaises(SystemExit):
            stream.buffer = io.BytesIO(b"broken packet")
            lamp.receive("0" * 64, 13)
        self.assertEqual((slot / "build.json").read_text(), "{}")

    def test_bad_source_tree_never_connects(self):
        def download(*args, **kwargs):
            (self.root / "build" / "TREE").write_text("other tree")
        with patch.object(subprocess, "run", side_effect=download), patch.object(host, "git", return_value="tree"), \
                patch.object(host, "remote") as remote, self.assertRaises(host.arm.Refused):
            host.prepare(self.root, host.TESTED, "tip", 1, "lamp-7071")
        remote.assert_not_called()

    def test_archive_and_its_member_are_both_verified(self):
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w") as archive:
            member = tarfile.TarInfo("dir/file")
            member.size = 3
            archive.addfile(member, io.BytesIO(b"new"))
        data = buf.getvalue()
        spec = dict(url="https://example.invalid/file", bytes=3, sha256=hashlib.sha256(b"new").hexdigest(),
                    archive=dict(bytes=len(data), sha256=hashlib.sha256(data).hexdigest(), member="dir/file"))
        with patch.object(host.urllib.request, "urlopen", side_effect=lambda *a, **kw: io.BytesIO(data)):
            host.model(spec, self.root / "file")
            self.assertEqual((self.root / "file").read_bytes(), b"new")
            with self.assertRaises(host.arm.Refused):
                host.model(dict(spec, sha256="0" * 64), self.root / "bad")
            spec["archive"]["sha256"] = "0" * 64
            with self.assertRaises(host.arm.Refused):
                host.model(spec, self.root / "bad-archive")

    def test_failed_backup_prevents_switch_and_mask(self):
        with patch.object(lamp, "archive_size", return_value=0), patch.object(lamp, "capacity"), \
                patch.object(lamp, "receive"), patch.object(lamp, "backup", side_effect=OSError), \
                patch.object(lamp, "switch") as switch, patch.object(lamp, "hold_body") as hold:
            with self.assertRaises(OSError):
                lamp.run("on", "digest", "4")
            switch.assert_not_called()
            hold.assert_not_called()

    def test_mute_conflict_in_either_direction_stops_before_switching(self):
        for path in (lamp.VOICE, lamp.GATE, lamp.OLD):
            path.parent.mkdir()
        lamp.OLD.touch()
        lamp.VOICE.write_text('{"muted":true}')
        lamp.same_mute()  # first use inherits the voice's record
        lamp.GATE.write_text('{"muted":false}')
        with self.assertRaises(SystemExit):
            lamp.same_mute()
        lamp.VOICE.write_text('{"muted":false}')
        lamp.GATE.write_text('{"muted":true}')
        with self.assertRaises(SystemExit):
            lamp.same_mute()

    def test_only_a_matching_restart_guard_is_ignored(self):
        lamp.VOICE.parent.mkdir()
        lamp.VOICE.write_text('{"muted":true, "clock_id":"now", "through_us":42}')
        guard = lamp.VOICE.with_name("record.json.restart-guard")
        guard.write_text("now\n41\n")
        self.assertTrue(lamp.muted(lamp.VOICE))
        guard.write_text("now\n42\n")
        self.assertFalse(lamp.muted(lamp.VOICE))

    def test_space_before_first_write_and_backup_counted_once(self):
        with patch.object(lamp, "archive_size", return_value=8 * lamp.GIB), \
                patch.object(lamp.shutil, "disk_usage") as disk, patch.object(lamp, "receive") as receive:
            disk.return_value.free = 3 * lamp.GIB
            with self.assertRaisesRegex(SystemExit, "12.00 GiB"):
                lamp.run("on", "digest", str(lamp.GIB))
            receive.assert_not_called()
            self.assertFalse(lamp.TRIAL.exists())
            disk.return_value.free = 4 * lamp.GIB
        with patch.object(lamp.shutil, "disk_usage", disk):
            lamp.BACKUP.parent.mkdir()
            lamp.BACKUP.write_bytes(b"first backup")
            self.assertEqual(lamp.archive_size(), 0)
            lamp.capacity(lamp.GIB, lamp.archive_size())

    def test_exclusions_leave_sign_ins_and_authored_skills(self):
        import fnmatch
        def skipped(path):
            return any(fnmatch.fnmatchcase(str(parent), rule) for parent in Path(path).parents
                       for rule in lamp.exclusions())
        for prefix in ("var/lib/pai-", "var/lib/lampos-"):
            for path in ("tasks/.local/state/harness/runtime/node", "tasks/.harness/cli/0.7.80/cli.js",
                         "hermes.old/.hermes/hermes-agent/venv", "openclaw/node/bin/node"):
                self.assertTrue(skipped(prefix + path), path)
            for path in ("tasks/.local/share/harness/cli/data/auth", "tasks/.harness/cli/data/id",
                         "openclaw/state/openclaw.json", "hermes/.hermes/skills/mine/skill.toml"):
                self.assertFalse(skipped(prefix + path), path)

    def test_only_our_masks_leave_and_only_running_units_resume(self):
        lamp.STATE.parent.mkdir()
        lamp.MASK.parent.mkdir()
        timer, rollback, updater = lamp.UPDATES
        owner = lamp.MASK.parent / rollback
        owner.symlink_to("/dev/null")
        before = owner.lstat().st_ino
        info = {}
        with patch.object(lamp, "prop", side_effect=lambda u, _: "active" if u == updater else "inactive"), \
                patch.object(lamp, "hold_body"), patch.object(lamp, "updates_off"), \
                patch.object(subprocess, "run") as call:
            lamp.pause_updates(info)
            for unit in lamp.UPDATES:
                self.assertEqual(str((lamp.MASK.parent / unit).readlink()), "/dev/null")
            self.assertEqual(json.loads(lamp.STATE.read_bytes())["resume"], [updater])
            lamp.resume_updates(info)
            call.assert_called_with(["systemctl", "start", updater], check=True)
        self.assertFalse((lamp.MASK.parent / updater).is_symlink())
        self.assertFalse((lamp.MASK.parent / timer).is_symlink())
        self.assertEqual(owner.lstat().st_ino, before)

    def test_running_timer_is_stopped_before_its_mask(self):
        lamp.STATE.parent.mkdir()
        timer = "lamp-update-back.timer"
        seen = []
        def control(argv, check):
            if argv == ["systemctl", "stop", timer]:
                seen.append((lamp.MASK.parent / timer).is_symlink())
        with patch.object(lamp, "prop", side_effect=lambda u, _: "active" if u == timer else "inactive"), \
                patch.object(lamp, "hold_body"), patch.object(lamp, "updates_off"), \
                patch.object(subprocess, "run", side_effect=control):
            lamp.pause_updates({})
        self.assertEqual(seen, [False])
        self.assertTrue((lamp.MASK.parent / timer).is_symlink())

    def test_active_rollback_blocks_trial_without_masking(self):
        with patch.object(lamp, "prop", return_value="active"), self.assertRaises(SystemExit):
            lamp.pause_updates({})
        self.assertFalse(lamp.STATE.exists())
        self.assertEqual(list(lamp.MASK.parent.iterdir()), [])

    def test_foreign_override_is_preserved(self):
        lamp.MASK.parent.mkdir()
        lamp.MASK.symlink_to("another-unit")
        with self.assertRaises(SystemExit), patch.object(subprocess, "run") as run:
            lamp.hold_body()
        run.assert_not_called()
        self.assertEqual(str(lamp.MASK.readlink()), "another-unit")

    def test_mask_alone_is_not_enough(self):
        with patch.object(subprocess, "check_output", side_effect=["masked", "active"]), self.assertRaises(SystemExit):
            lamp.body_off()

    def test_after_boot_back_does_not_reapply_trial_state(self):
        with patch.object(lamp, "installed") as installed, patch.object(lamp, "switch") as switch:
            lamp.run("back")
            lamp.run("check")
            switch.assert_not_called()
            self.assertEqual(installed.call_count, 2)


if __name__ == "__main__":
    unittest.main()
