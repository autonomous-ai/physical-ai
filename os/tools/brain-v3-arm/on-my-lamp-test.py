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
import threading
import time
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
        for name in ("MARK", "STATE", "CONTROL", "PROC", "TRIAL", "BACKUP", "OLD", "VOICE", "GATE"):
            change = patch.object(lamp, name, self.root / name / name)
            change.start()
            self.addCleanup(change.stop)
        lamp.CONTROL.parent.mkdir()
        change = patch.object(lamp, "PARTS", self.parts)
        change.start()
        self.addCleanup(change.stop)
        change = patch.object(host, "CACHE", self.root / "cache")
        change.start()
        self.addCleanup(change.stop)
        # Only the tests of the backup itself copy anything.
        self.backup = lamp.backup
        change = patch.object(lamp, "backup")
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

    def test_both_on_paths_refuse_an_older_green_build_before_ssh(self):
        for extra, branch in (([], host.TESTED), (["--newest"], host.NEWEST)):
            for policy in ([""], ["new", ""], ["new", "old"]):
                with self.subTest(branch=branch, policy=policy), \
                        patch.object(host, "select", return_value=("a" * 40, 25)) as select, \
                        patch.object(host, "git", side_effect=policy), patch.object(host, "remote") as remote, \
                        patch("builtins.input") as confirm, self.assertRaisesRegex(host.arm.Refused, "acts"):
                    host.main(["on", "lamp-7071", *extra])
                select.assert_called_once_with(branch)
                confirm.assert_not_called()
                remote.assert_not_called()

    def test_saying_no_never_connects(self):
        with patch.object(host, "select", return_value=("a" * 40, 25)) as select, \
                patch.object(host, "git", return_value="same") as git, patch.object(host, "remote") as remote, \
                patch("builtins.input", return_value=""), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            host.main(["on", "lamp-7071"])
            select.assert_called_once_with(host.TESTED)
            git.assert_called_with("ls-tree", "a" * 40, "--", host.ACTS_LATER)
            self.assertEqual(len(out.getvalue().splitlines()), 4)  # three lines then No change
            host.main(["back", "lamp-7071"])
            self.assertEqual(out.getvalue().count("The arm stays on"), 2)
            remote.assert_not_called()

    def test_no_option_to_replace_installed_body(self):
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

    def test_trial_requests_the_motor_and_refuses_a_build_without_it(self):
        def command(argv, **kwargs):
            if argv[0] == "gh":
                (argv[-1] / "TREE").write_text("tree")

        with patch.object(subprocess, "run", side_effect=command), patch.object(host, "git", return_value="tree"), \
                patch.object(host.arm, "plan", return_value=("script", ["pai-act"], [])) as plan, \
                patch.object(host, "remote") as remote, self.assertRaisesRegex(host.arm.Refused, "both pai-act and pai-body"):
            host.prepare(self.root, host.TESTED, "tip", 1, "lamp-7071")
        plan.assert_called_once_with(self.root / "build", self.root / "source", take=("pai-body",), home=True)
        remote.assert_not_called()

    def test_bad_source_tree_never_connects(self):
        def download(argv, **kwargs):
            if argv[0] == "gh":
                (argv[-1] / "TREE").write_text("other tree")
        with patch.object(subprocess, "run", side_effect=download), patch.object(host, "git", return_value="tree"), \
                patch.object(host, "remote") as remote, self.assertRaises(host.arm.Refused):
            host.prepare(self.root, host.TESTED, "tip", 1, "lamp-7071")
        remote.assert_not_called()

    def test_second_arm_of_a_build_downloads_nothing_and_a_corrupt_cache_is_fetched_again(self):
        binary = b"body"
        model_bytes = b"weights"
        spec = dict(url="https://example.invalid/m.bin", bytes=len(model_bytes),
                    sha256=hashlib.sha256(model_bytes).hexdigest(), path="/opt/pai/models/m.bin")
        calls = []

        def command(argv, **kwargs):
            calls.append(argv[0] if argv[0] != "git" else argv[3])
            if argv[0] == "gh":
                (argv[-1] / "TREE").write_text("tree")
                (argv[-1] / "pai-body").write_bytes(binary)
                (argv[-1] / "pai-act").write_bytes(b"act")
                (argv[-1] / "SHA256SUMS").write_text(hashlib.sha256(binary).hexdigest() + "  pai-body\n")
            elif argv[0] == "git":
                kwargs["stdout"].write(b"source")
            elif argv[0] == "tar":
                (argv[-1] / host.arm.PRODUCT).mkdir(parents=True)
                (argv[-1] / host.arm.PRODUCT / "models.json").write_text(json.dumps({"models": [spec]}))

        def fetched(*args, **kwargs):
            calls.append("urlopen")
            return io.BytesIO(model_bytes)

        tip, later = "a" * 40, "b" * 40

        def arm_once(n, sha=tip):
            tmp = self.root / f"run{n}"
            tmp.mkdir()
            with patch.object(subprocess, "run", side_effect=command), patch.object(host, "git", return_value="tree"), \
                    patch.object(host.arm, "plan", return_value=("script", ["pai-act", "pai-body"],
                                                                 [spec["sha256"] + " models/m.bin"])), \
                    patch.object(host.urllib.request, "urlopen", side_effect=fetched), \
                    patch.object(host, "remote", return_value=b"[]"), contextlib.redirect_stdout(io.StringIO()):
                return host.prepare(tmp, host.TESTED, sha, 1, "lamp-7071")

        arm_once(1)
        self.assertEqual(calls, ["gh", "archive", "tar", "urlopen"])
        calls.clear()
        bundle = arm_once(2)
        self.assertEqual(calls, ["tar"])
        with tarfile.open(bundle) as sent:
            self.assertEqual(sent.extractfile("files/m.bin").read(), model_bytes)
        # A cached file that fails its check is fetched again, never sent.
        root = self.root / "cache"
        cache, models = root / tip, root / "models"
        (cache / "build" / "pai-body").write_bytes(b"bad!")
        (models / spec["sha256"]).write_bytes(b"bad!bad")
        calls.clear()
        bundle = arm_once(3)
        self.assertEqual(calls, ["gh", "tar", "urlopen"])
        self.assertEqual((cache / "build" / "pai-body").read_bytes(), binary)
        with tarfile.open(bundle) as sent:
            self.assertEqual(sent.extractfile("pai-body").read(), binary)
            self.assertEqual(sent.extractfile("files/m.bin").read(), model_bytes)
        self.assertEqual(sorted(p.name for p in cache.iterdir()), ["build", "source.tar"])
        # A second build reuses the one model copy; the older build and unlisted models go,
        # and nothing the tool did not make is touched.
        (models / ("0" * 64)).write_bytes(b"old")
        (models / ("0" * 64 + ".77.part")).write_bytes(b"ol")
        (models / "notes.txt").write_text("mine")
        (root / "photos").mkdir()
        (root / "photos" / "a.jpg").write_bytes(b"jpg")
        (root / "list.txt").write_text("mine")
        calls.clear()
        bundle = arm_once(4, sha=later)
        self.assertEqual(calls, ["gh", "archive", "tar"])
        with tarfile.open(bundle) as sent:
            self.assertEqual(sent.extractfile("files/m.bin").read(), model_bytes)
        self.assertEqual(sorted(p.name for p in root.iterdir()),
                         [host.MARKER, ".lock", later, "list.txt", "models", "photos"])
        self.assertEqual((root / "photos" / "a.jpg").read_bytes(), b"jpg")
        self.assertEqual(sorted(p.name for p in models.iterdir()), sorted([spec["sha256"], "notes.txt"]))

    def test_a_folder_the_tool_did_not_make_is_refused_and_left_untouched(self):
        root = self.root / "cache"
        (root / ("c" * 40)).mkdir(parents=True)
        (root / "file").write_text("mine")
        with patch.object(host, "gather") as gather, self.assertRaisesRegex(host.arm.Refused, host.MARKER):
            host.prepare(self.root, host.TESTED, "a" * 40, 1, "lamp-7071")
        gather.assert_not_called()
        self.assertEqual(sorted(p.name for p in root.iterdir()), ["c" * 40, "file"])

    def test_a_second_arm_at_once_waits_for_the_first_and_names_it(self):
        waits = []

        def flock(fd, op):
            waits.append(op)
            if op & host.fcntl.LOCK_NB:
                raise BlockingIOError

        root = self.root / "cache"
        root.mkdir()
        (root / host.MARKER).touch()
        (root / ".lock").write_text("4242")
        out = io.StringIO()
        with patch.object(host.fcntl, "flock", side_effect=flock), \
                patch.object(host, "gather", return_value="bundle") as gather, contextlib.redirect_stdout(out):
            self.assertEqual(host.prepare(self.root, host.TESTED, "a" * 40, 1, "lamp-7071"), "bundle")
        self.assertEqual(waits, [host.fcntl.LOCK_EX | host.fcntl.LOCK_NB, host.fcntl.LOCK_EX])
        self.assertIn("Another arm (pid 4242) is fetching this build. Waiting for it to finish.", out.getvalue())
        self.assertEqual((root / ".lock").read_text(), str(host.os.getpid()))
        gather.assert_called_once()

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

    def test_failed_backup_prevents_switch(self):
        """And the agent works again, and so does the updater."""
        self.lamp_with_data()
        order = []
        def command(argv, **kwargs):
            order.append(argv[:2])
            return subprocess.CompletedProcess(argv, 2 if argv[0] == "tar" else 0, stderr="tar: no space\n")
        with patch.object(lamp, "backup", self.backup), patch.object(lamp, "body_on"), \
                patch.object(lamp, "pause_updates", side_effect=lambda _: lamp.STATE.touch()), \
                patch.object(lamp, "resume_updates") as resumed, patch.object(lamp, "switch") as switch, \
                patch.object(lamp, "prop", return_value="active"), patch.object(subprocess, "run", side_effect=command), \
                contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
            with self.assertRaises(subprocess.CalledProcessError):
                lamp.apply("on")
            switch.assert_not_called()
            resumed.assert_called_once()
        self.assertEqual(order, [["systemctl", "stop"], ["tar", "-cf"], ["systemctl", "start"]])
        self.assertIn("no space", err.getvalue())
        self.assertFalse(lamp.BACKUP.exists())

    def test_the_backup_belongs_to_the_switch_and_not_to_the_connection(self):
        with patch.object(lamp, "archive_size", return_value=0), patch.object(lamp, "capacity"), \
                patch.object(lamp, "receive"), patch.object(lamp, "body_on"), patch.object(lamp, "supervised") as switch:
            lamp.run("on", "digest", "4")
            lamp.backup.assert_not_called()
            switch.assert_called_once_with("on")

    def test_a_later_trial_leaves_the_agent_alone(self):
        lamp.BACKUP.parent.mkdir()
        lamp.BACKUP.write_bytes(b"first backup")
        with patch.object(lamp, "prop") as asked, patch.object(subprocess, "run") as command, \
                contextlib.redirect_stdout(io.StringIO()):
            self.backup()
            asked.assert_not_called()
            command.assert_not_called()

    def lamp_with_data(self):
        for name in ("pai", "pai-hermes", "pai-memory"):
            (self.root / "var/lib" / name).mkdir(parents=True)
            (self.root / "var/lib" / name / "kept").write_text(name)
        (self.root / "var/lib/pai-hermes/state.db").write_bytes(b"0" * (32 << 20))
        (lamp.TRIAL / "home").mkdir(parents=True)
        (lamp.TRIAL / "home/build.json").write_text("{}")
        lamp.STATE.parent.mkdir(exist_ok=True)
        change = patch.object(lamp, "packing", return_value=["-C", str(self.root), "var/lib/pai", "var/lib/pai-hermes",
                                                             "var/lib/pai-memory"])
        change.start()
        self.addCleanup(change.stop)

    @unittest.skipUnless("GNU tar" in subprocess.run(["tar", "--version"], stdout=subprocess.PIPE, text=True).stdout,
                         "the lamp's tar is GNU's")
    def test_a_copy_while_somebody_writes(self):
        """Fifth, 28 Dec: three times `on` ended at its backup, as the agent wrote. It rests now, and whoever else writes ends nothing."""
        self.lamp_with_data()
        run = subprocess.run
        for writer, running in (("pai-hermes", True), ("pai-memory", True), ("pai-hermes", False)):
            with self.subTest(writer=writer, agent_runs=running):
                lamp.BACKUP.unlink(missing_ok=True)
                rests, over = threading.Event(), threading.Event()
                folder = self.root / "var/lib" / writer
                def writes():
                    n = 0
                    while not over.is_set():
                        if writer == "pai-hermes" and rests.is_set():
                            over.wait(0.001)
                            continue
                        with (folder / "state.db").open("ab") as out:
                            out.write(b"1" * 4096)
                        (folder / f"new-{n}").touch()
                        (folder / f"new-{n - 1}").unlink(missing_ok=True)
                        n += 1
                (folder / "state.db").write_bytes(b"0" * (32 << 20))
                def command(argv, **kwargs):
                    if argv[0] != "systemctl":
                        return run(argv, **kwargs)
                    self.assertEqual(argv[2:], ["pai-hermes-gateway.service"])
                    if argv[1] == "stop":
                        rests.set()
                        time.sleep(0.1)  # its last write
                    else:
                        rests.clear()
                    return subprocess.CompletedProcess(argv, 0)
                state = lambda unit, _: "active" if running and "hermes" in unit else "inactive"
                thread = threading.Thread(target=writes)
                thread.start()
                try:
                    with patch.object(lamp, "prop", side_effect=state), patch.object(subprocess, "run", side_effect=command), \
                            contextlib.redirect_stdout(io.StringIO()) as out:
                        self.assertGreater(lamp.archive_size(), 32 << 20)
                        self.backup()
                    self.assertFalse(rests.is_set(), "the agent works again")
                finally:
                    over.set()
                    thread.join()
                with tarfile.open(lamp.BACKUP) as saved:
                    self.assertEqual(saved.extractfile("var/lib/pai/kept").read(), b"pai")
                    self.assertGreaterEqual(saved.getmember(f"var/lib/{writer}/state.db").size, 32 << 20)
                rested = writer == "pai-hermes" and running
                self.assertEqual("Still written to during the copy: var/lib/" + writer in out.getvalue(), not rested, out.getvalue())
                self.assertNotIn("state.db", out.getvalue())

    def test_only_a_switch_that_would_reopen_a_muted_lamp_stops(self):
        for path in (lamp.VOICE, lamp.GATE, lamp.OLD):
            path.parent.mkdir()
        lamp.OLD.touch()
        lamp.VOICE.write_text('{"muted":true}')
        lamp.same_mute("on")  # first use inherits the voice's record
        # A muted, B open: on would reopen it; back starts A muted (lamp-52e6, 31 Dec).
        lamp.GATE.write_text('{"muted":false}')
        with self.assertRaises(SystemExit):
            lamp.same_mute("on")
        lamp.same_mute("back")
        # A asleep, B open: on would wake it (lamp-361f, 31 Dec).
        lamp.VOICE.write_text('{"muted":true,"reason":"sleep"}')
        with self.assertRaises(SystemExit):
            lamp.same_mute("on")
        # B muted, A open: back would reopen it; on starts B muted.
        lamp.VOICE.write_text('{"muted":false}')
        lamp.GATE.write_text('{"muted":true}')
        with self.assertRaises(SystemExit):
            lamp.same_mute("back")
        lamp.same_mute("on")

    def test_only_a_matching_restart_guard_is_ignored(self):
        lamp.VOICE.parent.mkdir()
        lamp.VOICE.write_text('{"muted":true, "clock_id":"now", "through_us":42}')
        guard = lamp.VOICE.with_name("record.json.restart-guard")
        guard.write_text("now\n41\n")
        self.assertTrue(lamp.muted(lamp.VOICE))
        guard.write_text("now\n42\n")
        self.assertFalse(lamp.muted(lamp.VOICE))

    def test_space_before_first_write_and_backup_counted_once(self):
        with patch.object(lamp, "body_on"), patch.object(lamp, "archive_size", return_value=8 * lamp.GIB), \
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
        lamp.CONTROL.mkdir()
        timer, rollback, updater = lamp.UPDATES
        owner = lamp.CONTROL / rollback
        owner.symlink_to("/dev/null")
        before = owner.lstat().st_ino
        info = {}
        with patch.object(lamp, "prop", side_effect=lambda u, _: "active" if u == updater else "inactive"), \
                patch.object(lamp, "updates_off"), \
                patch.object(subprocess, "run") as call:
            lamp.pause_updates(info)
            for unit in lamp.UPDATES:
                self.assertEqual(str((lamp.CONTROL / unit).readlink()), "/dev/null")
            self.assertEqual(json.loads(lamp.STATE.read_bytes())["resume"], [updater])
            lamp.resume_updates(info)
            call.assert_called_with(["systemctl", "start", updater], check=True)
        self.assertFalse((lamp.CONTROL / updater).is_symlink())
        self.assertFalse((lamp.CONTROL / timer).is_symlink())
        self.assertEqual(owner.lstat().st_ino, before)

    def test_running_timer_is_stopped_before_its_mask(self):
        lamp.STATE.parent.mkdir()
        timer = "lamp-update-back.timer"
        seen = []
        def control(argv, check):
            if argv == ["systemctl", "stop", timer]:
                seen.append((lamp.CONTROL / timer).is_symlink())
        with patch.object(lamp, "prop", side_effect=lambda u, _: "active" if u == timer else "inactive"), \
                patch.object(lamp, "updates_off"), \
                patch.object(subprocess, "run", side_effect=control):
            lamp.pause_updates({})
        self.assertEqual(seen, [False])
        self.assertTrue((lamp.CONTROL / timer).is_symlink())

    def test_active_rollback_blocks_trial_without_masking(self):
        with patch.object(lamp, "prop", return_value="active"), self.assertRaises(SystemExit):
            lamp.pause_updates({})
        self.assertFalse(lamp.STATE.exists())
        self.assertEqual(list(lamp.CONTROL.iterdir()), [])

    def test_owner_mask_or_stopped_body_prevents_trial_without_changing_it(self):
        lamp.CONTROL.mkdir()
        mask = lamp.CONTROL / lamp.BODY
        mask.symlink_to("/dev/null")
        for values in (["masked"], ["loaded", "failed"], ["loaded", "inactive"], ["loaded", "active", "0"]):
            with self.subTest(values=values), patch.object(lamp, "prop", side_effect=values), \
                    patch.object(subprocess, "run") as run, self.assertRaisesRegex(SystemExit, "arm service"):
                lamp.run("on", "digest", "4")
            run.assert_not_called()
            self.assertEqual(str(mask.readlink()), "/dev/null")
            self.assertFalse(lamp.STATE.exists())

    def test_on_and_check_use_build_body_and_acts_and_back_restores_installed_body(self):
        slot = lamp.TRIAL / "home"
        slot.mkdir(parents=True)
        lamp.STATE.parent.mkdir()
        (slot / "build.json").write_text(json.dumps(dict(branch=host.TESTED, sha="a" * 40, date="today")))
        def process(pid, parts, part):
            binary = parts / part / "current" / ("pai-" + part)
            binary.parent.mkdir(parents=True)
            binary.touch()
            folder = lamp.PROC / pid
            folder.mkdir(parents=True)
            (folder / "exe").symlink_to(binary)

        process("123", lamp.PARTS, "body")
        process("124", lamp.TRIAL / "shown/opt", "body")
        process("125", lamp.TRIAL / "shown/opt", "act")

        def status(unit, key):
            if unit in (lamp.BODY, "pai-act.service"):
                pid = "124" if lamp.MARK.exists() else "123"
                return {"LoadState": "loaded", "ActiveState": "active", "MainPID": pid if unit == lamp.BODY else "125"}[key]
            self.assertIn(unit, (*lamp.UPDATES, "lamp-update-apply.service"))
            if key == "LoadState":
                return "masked" if (lamp.CONTROL / unit).is_symlink() else "loaded"
            return "inactive"
        def command(argv, **kwargs):
            self.assertNotIn(lamp.BODY, argv)
            self.assertFalse((lamp.CONTROL / lamp.BODY).is_symlink())
            if argv[0] == "sh" and argv[2] == "on":
                lamp.MARK.mkdir(parents=True)
                (lamp.MARK / "found").touch()
                (lamp.MARK / "placed").touch()
            if argv[0] == "sh" and argv[2] == "back":
                lamp.MARK.rename(self.root / "returned")
            return subprocess.CompletedProcess(argv, 0, stdout="")
        with patch.object(lamp, "prop", side_effect=status), patch.object(subprocess, "run", side_effect=command), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            lamp.apply("on")
            lamp.run("check")
            # Leave the body right but substitute a different act executable.
            (lamp.PROC / "125/exe").rename(lamp.PROC / "125/old")
            (lamp.PROC / "125/exe").touch()
            with self.assertRaisesRegex(SystemExit, "act service is running a different version"):
                lamp.run("check")
            lamp.apply("back")
            lamp.run("check")
        self.assertEqual(out.getvalue().count("arm service is running"), 4)
        self.assertFalse(lamp.STATE.exists())

    def test_motor_stops_in_updater_pause(self):
        slot = lamp.TRIAL / "home"
        slot.mkdir(parents=True)
        lamp.STATE.parent.mkdir()
        (slot / "build.json").write_text("{}")
        binary = lamp.PARTS / "body/current/pai-body"
        binary.parent.mkdir(parents=True)
        binary.touch()
        pid = lamp.PROC / "123"
        pid.mkdir(parents=True)
        (pid / "exe").symlink_to(binary)
        for state in ("inactive", "failed"):
            motor = "active"
            running = ["lamp-update-back.timer", "lamp-update.service"]
            resumed = []

            def status(unit, key):
                if unit == lamp.BODY:
                    return {"LoadState": "loaded", "ActiveState": motor, "MainPID": "123"}[key]
                if (lamp.CONTROL / unit).is_symlink():
                    return "masked" if key == "LoadState" else "inactive"
                return "active" if unit in running else "inactive"

            def control(argv, **kwargs):
                nonlocal motor
                if argv == ["systemctl", "stop", *lamp.UPDATES]:
                    motor = state
                if argv == ["systemctl", "daemon-reload"] and motor != "active":
                    # pai-setup-done.path can start the target again on reload.
                    if not (lamp.CONTROL / lamp.BODY).is_symlink():
                        motor = "active"
                if argv[1] == "start":
                    resumed.extend(argv[2:])

            with self.subTest(state=state), patch.object(lamp, "prop", side_effect=status), \
                    patch.object(subprocess, "run", side_effect=control), patch.object(lamp, "switch") as switch:
                with self.assertRaisesRegex(SystemExit, "arm service"):
                    lamp.apply("on")
                switch.assert_not_called()
                self.assertEqual(motor, state)
                self.assertEqual(resumed, running)
                self.assertFalse(lamp.STATE.exists())
                self.assertEqual(list(lamp.CONTROL.iterdir()), [lamp.CONTROL / lamp.BODY])
                (lamp.CONTROL / lamp.BODY).unlink()

    def test_back_waits_for_installed_motor_before_restoring_updates(self):
        lamp.STATE.parent.mkdir()
        lamp.STATE.write_text(json.dumps(dict(made=[], resume=["lamp-update.service"])))
        lamp.MARK.mkdir(parents=True)
        found = lamp.MARK / "found"
        found.touch()
        with patch.object(lamp, "switch", side_effect=lambda action: found.unlink()), \
                patch.object(lamp, "installed"), patch("time.sleep") as wait, contextlib.redirect_stderr(io.StringIO()) as err, \
                patch.object(lamp, "prop", side_effect=["activating", "active"]), \
                patch.object(subprocess, "run") as run:
            lamp.apply("back")
            self.assertFalse((lamp.CONTROL / lamp.BODY).is_symlink())
            wait.assert_called_once_with(1)
            self.assertEqual(err.getvalue().strip(), "The arm is still starting, stay clear.")
            self.assertEqual([c.args[0] for c in run.call_args_list],
                             [["systemctl", "daemon-reload"], ["systemctl", "start", "lamp-update.service"]])
            self.assertFalse(lamp.STATE.exists())

    def test_warning_is_visible_while_the_supervised_switch_is_still_running(self):
        log = self.root / "result"
        log.write_text("old message")
        out = io.StringIO()
        def wait(timeout):
            if not log.read_text():
                log.write_text("The arm is still starting, stay clear.\n")
                raise subprocess.TimeoutExpired("systemd-run", timeout)
            self.assertEqual(out.getvalue(), "The arm is still starting, stay clear.\n")
            with log.open("a") as f:
                f.write("Returned.\n")
        with patch.object(lamp, "LOGS", self.root), patch.object(subprocess, "Popen") as popen, \
                contextlib.redirect_stdout(out):
            worker = popen.return_value.__enter__.return_value
            worker.wait.side_effect = wait
            worker.returncode = 0
            lamp.supervised("back")
        self.assertEqual(out.getvalue(), "The arm is still starting, stay clear.\nReturned.\n")

    def test_back_runs_the_code_sent_now_not_the_copy_laid_at_arm_time(self):
        home = lamp.TRIAL / "home"
        home.mkdir(parents=True)
        (home / "lamp_side.py").write_text("old copy")
        (home / "lamp_side.py").chmod(0o640)
        code = (Path(__file__).parent / "lamp_side.py").read_text()
        seen = []
        def popen(command):
            seen.append((home / "lamp_side.py").read_text())
            worker = unittest.mock.MagicMock()
            worker.__enter__.return_value.returncode = 0
            return worker
        with patch.object(lamp, "LOGS", self.root / "logs"), patch.object(subprocess, "Popen", side_effect=popen), \
                patch.object(sys, "orig_argv", ["python3", "-IBc", code, "back"]), \
                contextlib.redirect_stdout(io.StringIO()) as out:
            lamp.supervised("back")
            lamp.supervised("back")
        self.assertEqual(seen, [code, code])
        self.assertEqual((home / "lamp_side.py").stat().st_mode & 0o777, 0o640)
        kept = list(home.glob("lamp_side.py.*"))
        self.assertEqual([p.read_text() for p in kept], ["old copy"])
        self.assertIn(hashlib.sha256(b"old copy").hexdigest(), out.getvalue())

    def test_unsettled_arm_never_reported_as_stopped(self):
        with patch.object(lamp, "prop", side_effect=["loaded", "activating"]), \
                self.assertRaisesRegex(SystemExit, "Keep clear"):
            lamp.body_on()

    def test_active_old_body_does_not_prove_the_new_build(self):
        folder = lamp.PROC / "123"
        folder.mkdir(parents=True)
        (folder / "exe").touch()
        expected = lamp.TRIAL / "shown/opt/body/current/pai-body"
        expected.parent.mkdir(parents=True)
        expected.touch()
        with patch.object(lamp, "prop", side_effect=["loaded", "active", "123"]), \
                self.assertRaisesRegex(SystemExit, "arm service is running a different version"):
            lamp.body_on(trial=True)

    def test_check_reports_a_stopped_arm_without_trying_to_start_it(self):
        lamp.STATE.parent.mkdir()
        lamp.STATE.write_text(json.dumps(dict(branch=host.TESTED, sha="a" * 40, date="today")))
        lamp.MARK.mkdir(parents=True)
        (lamp.MARK / "placed").touch()
        with patch.object(lamp, "updates_off"), patch.object(lamp, "switch"), \
                patch.object(lamp, "prop", side_effect=["loaded", "failed"]), \
                patch.object(subprocess, "run") as run, contextlib.redirect_stdout(io.StringIO()), \
                self.assertRaisesRegex(SystemExit, "arm service"):
            lamp.run("check")
        run.assert_not_called()

    def test_body_fault_does_not_block_back_or_leave_updates_paused(self):
        lamp.STATE.parent.mkdir()
        lamp.STATE.write_text(json.dumps(dict(made=[], resume=[])))
        lamp.MARK.mkdir(parents=True)
        (lamp.MARK / "found").touch()
        def restored(_action):
            lamp.MARK.rename(self.root / "restored")

        with patch.object(lamp, "switch", side_effect=restored) as switch, patch.object(lamp, "prop", return_value="masked"), \
                patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 0)), \
                contextlib.redirect_stdout(io.StringIO()), self.assertRaisesRegex(SystemExit, "arm service"):
            lamp.apply("back")
        switch.assert_called_once_with("back")
        self.assertFalse(lamp.STATE.exists())

    def test_back_error_resumes_updates_only_after_the_trial_units_are_gone(self):
        lamp.STATE.parent.mkdir()
        lamp.STATE.write_text(json.dumps(dict(made=[], resume=[])))
        lamp.MARK.mkdir(parents=True)
        found = lamp.MARK / "found"
        found.touch()

        def failed(_action):
            if returned:
                found.unlink()
            raise SystemExit("return failed")

        for returned in (False, True):
            with self.subTest(returned=returned), patch.object(lamp, "switch", side_effect=failed), \
                    patch.object(lamp, "resume_updates") as resume, self.assertRaisesRegex(SystemExit, "return failed"):
                lamp.apply("back")
            self.assertEqual(resume.called, returned)

    def test_after_boot_back_does_not_reapply_trial_state(self):
        with patch.object(lamp, "installed") as installed, patch.object(lamp, "switch") as switch:
            lamp.run("back")
            lamp.run("check")
            switch.assert_not_called()
            self.assertEqual(installed.call_count, 2)


if __name__ == "__main__":
    unittest.main()
