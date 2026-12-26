#!/usr/bin/env python3
"""The B arm script maker's own tests: python3 -B -I os/tools/brain-v3-arm/arm-test.py"""

import hashlib
import importlib.util
import os
import shutil
import subprocess
import tarfile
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
        os.makedirs(os.path.join(self.root, "os", "crates", "thought"))
        sums = []
        for name in ("pai-world", "pai-voice", "pai-mind", "pai-thought", "pai-bus", "pai-other",
                     "pai-same-voice", "pai-turn-end", "pai-body", "pai-body-measure", "pai-body-mood", "pai-act",
                     "pai-setup", *arm.NEW_VOICE):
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
        product = os.path.join("os", "deploy", "product")
        self.unit(product, "pai-act")
        self.unit(product, "pai-setup-settings", UNIT % ("the yeses", "setup", "pai-setup settings"))
        self.unit(product, "pai-act-run@", UNIT % ("one act", "act", "pai-act"))
        with open(os.path.join(self.root, product, "pai-act-run.socket"), "w") as f:
            f.write("# A comment\n[Socket]\nListenStream=/run/pai-act-run/run.sock\nAccept=yes\n")
        self.unit(os.path.join("os", "crates", "mind"), "pai-mind")
        self.unit(os.path.join("os", "crates", "thought"), "pai-thought")
        for name in arm.NEW_VOICE:
            crate = os.path.join("os", "crates", name[len("pai-"):])
            os.makedirs(os.path.join(self.root, crate))
            self.unit(crate, name)
        # What the build brings beside its programs, by the updater's own two lists.
        self.write(arm.INSTALL, """
    skill_file!("faq", "skill.toml"),
    skill_file!("faq", "moves/nod.json"),
    // skill_file!("not-yet", "skill.toml"),
    core_brief!("faq"),
""")
        self.write("skills/faq/skill.toml", "the build's faq")
        self.write("skills/faq/moves/nod.json", "{}")
        self.write("skills/faq/tests/test.toml", "stays in the repo")
        self.write(os.path.join(arm.BRIEFS, "faq.py"), "the build's brief")
        self.write(arm.SDK_LIST, """pub const FILES: &[(&str, &[u8])] = &[
    ("pai/__init__.py", include_bytes!("../../../../sdk/python/src/pai/__init__.py")),
];
""")
        self.write("sdk/python/src/pai/__init__.py", "the build's SDK")

    def write(self, path, text):
        path = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)

    def unit(self, folder, name, text=None):
        part = name[len("pai-"):]
        with open(os.path.join(self.root, folder, name + ".service"), "w") as f:
            f.write(text if text is not None else UNIT % (name, part, name))

    def make(self, swap=("pai-world", "pai-voice"), new=("pai-mind",), tools=("pai-bus",), stop=(), own=()):
        return arm.make(self.artifact, self.root, list(swap), list(new), list(tools), list(stop), list(own))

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
        self.assertIn('TOOLS="pai-bus pai-same-voice pai-turn-end"', text)
        self.assertIn("(DIR holds the six binaries from the artifact and carried.tar)", text)
        self.assertIn("from the artifact of tree " + "ab" * 20, text)
        self.assertNotRegex(text, r"@[A-Z]+@")
        path = os.path.join(self.f.dir, "barm-steps.sh")
        with open(path, "w") as f:
            f.write(text)
        subprocess.run(["sh", "-n", path], check=True)

    def test_each_sum_is_the_artifacts_and_only_the_set_is_pinned(self):
        text = self.f.make()
        for name in ("pai-world", "pai-voice", "pai-mind", "pai-bus", "pai-same-voice", "pai-turn-end"):
            digest = hashlib.sha256(("binary " + name).encode()).hexdigest()
            self.assertIn("%s  %s\n" % (digest, name), text)
        self.assertNotIn("pai-other", text)

    def test_a_swapped_voice_carries_its_helpers_and_its_turn_end_model(self):
        """pai-voice starts pai-same-voice and pai-turn-end beside its own binary, and reads the
        turn-end model there: a swapped voice gets all three in the trial folder (the PM's 04:35)."""
        text = self.f.make()
        for name in ("pai-same-voice", "pai-turn-end"):
            self.assertRegex(text, r"[0-9a-f]{64}  %s\n" % name)
        # Everything in a swapped part's A folder is copied first, from A's start line, and B's own
        # binaries go on top (the PM's 05:05): the copy comes before the install.
        copy = text.index('cp -a "$f" "$t"')
        install = text.index('install -m 0755 "$SRC/$b" "$BIN/.$b.b-arm-new"')
        self.assertLess(copy, install)
        self.assertIn('grep "^ExecStart=$A/[a-z0-9-]*/current/$b', text)
        # A voice left as A's runs beside its own helpers: none is carried, nothing copied.
        unswapped = self.f.make(swap=("pai-world",), new=())
        self.assertIn('TOOLS="pai-bus"', unswapped)
        self.assertNotIn("pai-same-voice", unswapped)

    def test_a_swapped_body_carries_its_measure_and_mood(self):
        self.f.unit(os.path.join("os", "deploy", "product"), "pai-body")
        text = self.f.make(swap=("pai-world", "pai-voice", "pai-body"))
        for name in ("pai-body-measure", "pai-body-mood"):
            self.assertRegex(text, r"[0-9a-f]{64}  %s\n" % name)
        self.assertIn('TOOLS="pai-bus pai-same-voice pai-turn-end"', self.f.make())

    def test_a_swapped_voice_whose_helper_the_artifact_lacks(self):
        os.remove(os.path.join(self.f.artifact, "pai-turn-end"))
        self.assertRaises(arm.Refused, self.f.make)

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
        self.assertIn("  start_all $NEW\n", text)
        self.assertIn("  systemctl restart \"$@\" && return 0\n", text)


    def test_the_archive_is_the_updaters_lists_and_the_same_bytes_each_time(self):
        first = self.f.make()
        path = os.path.join(self.f.artifact, "carried.tar")
        before = arm.sha256(path)
        self.assertIn("%s  carried.tar\n" % before, first)
        with tarfile.open(path) as tar:
            files = sorted(e.name for e in tar if e.isfile())
            self.assertEqual({(e.uid, e.gid, e.mode) for e in tar if e.isfile()}, {(0, 0, 0o644)})
        self.assertEqual(files, ["sdk-python/pai/__init__.py", "skills/faq/moves/nod.json",
                                 "skills/faq/scripts/agent.py", "skills/faq/skill.toml"])
        self.f.make()
        self.assertEqual(arm.sha256(path), before)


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

    def test_a_carried_file_the_repo_lacks(self):
        os.remove(os.path.join(self.f.root, "skills", "faq", "skill.toml"))
        with self.assertRaises(OSError):
            self.f.make()

    def test_lists_that_name_no_file(self):
        self.f.write(arm.SDK_LIST, "pub const FILES: &[(&str, &[u8])] = &[];")
        self.refused("name no file")

    def test_an_added_part_with_no_unit(self):
        self.refused("pai-other has no unit", new=("pai-mind", "pai-other"))

    def test_a_swapped_program_the_product_does_not_have(self):
        self.refused("pai-other has no unit", swap=("pai-world", "pai-voice", "pai-other"))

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

    def test_the_mind_with_the_voice_on_the_lamp(self):
        self.refused("pai-mind needs pai-voice swapped", swap=("pai-world",))

    def test_the_stream_with_the_voice_on_the_lamp(self):
        self.refused("pai-thought needs pai-voice swapped", swap=("pai-world",), new=("pai-thought",))

    def test_the_old_voice_goes_for_the_four_together_or_stays(self):
        together = "pai-sound, pai-hear, pai-speak, pai-same-voice together"
        self.refused(together, swap=("pai-world",), stop=("pai-voice",))
        self.refused(together, swap=("pai-world",), stop=("pai-voice",), new=("pai-mind", "pai-sound", "pai-hear"))
        self.refused(together, new=("pai-mind", "pai-speak"))

    def test_the_builds_own_line_for_a_program_that_is_not_swapped(self):
        self.refused("is not swapped", own=("pai-mind",))

    def test_a_program_named_twice(self):
        self.refused("named twice", new=("pai-world",))

    def test_a_program_both_swapped_and_stopped(self):
        self.refused("named twice", stop=("pai-world",))


# A stand-in for systemd, as far as the script asks of it: units in etc/, B's units and drop-ins
# in run/, drop-ins applied in name order, and a start that does nothing on an unmet condition.
SYSTEMCTL = r"""#!/usr/bin/env python3
import os, subprocess, sys
lamp = os.environ["LAMP"]
etc, run, up = (os.path.join(lamp, d) for d in ("etc", "run", "up"))
bad = []  # the starts refused, as at the start limit
args = [a for a in sys.argv[1:] if a not in ("--value", "--no-block")]
verb, rest = args[0], args[1:]
def text(name):
    unit = name if name.endswith(".socket") else name + ".service"
    paths = [p for p in (os.path.join(d, unit) for d in (etc, run)) if os.path.isfile(p)]
    if not paths:
        return None
    drops = {f: os.path.join(d, name + ".service.d", f) for d in (etc, run)
             if os.path.isdir(os.path.join(d, name + ".service.d"))
             for f in os.listdir(os.path.join(d, name + ".service.d"))}
    return "\n".join(open(p).read() for p in paths[:1] + [drops[f] for f in sorted(drops)])
def flag(name):
    return os.path.join(up, name)
def show(name, unit):
    # What the unit sees at each path a line of its shows it another folder at, as its /proc/PID/root has it.
    for l in unit.splitlines():
        if l.startswith(("BindPaths=", "BindReadOnlyPaths=")):
            source, seen = l.split("=", 1)[1].split(":")
            if not os.path.isdir(source):
                sys.exit("no %s to show" % source)
            at = os.path.join(lamp, "proc", name, "root") + seen
            os.makedirs(os.path.dirname(at), exist_ok=True)
            os.symlink(source, at)
def stop(name):
    import shutil
    shutil.rmtree(os.path.join(lamp, "proc", name), ignore_errors=True)
    if name.endswith("@"):
        sys.exit(1)  # a template has no instance to stop
    if os.path.exists(flag(name)):
        os.remove(flag(name))
def start(name):
    unit = text(name)
    if unit is None:
        sys.exit(5)
    if os.path.exists(os.path.join(lamp, "refuse-" + name)):
        bad.append(name)
        return
    # Its first start fails; systemd's own next one, which the next look at it stands for, does not.
    if os.path.exists(os.path.join(lamp, "late-" + name)):
        os.rename(os.path.join(lamp, "late-" + name), os.path.join(lamp, "again-" + name))
        bad.append(name)
        return
    if any(l.startswith("ConditionPathExists=") and not os.path.exists(l.split("=", 1)[1]) for l in unit.splitlines()):
        return
    # An ExecCondition that exits 1 to 254 skips the start, as systemd does.
    for l in unit.splitlines():
        if l.startswith("ExecCondition="):
            r = subprocess.run(l.split("=", 1)[1].lstrip("-@:+!|"), shell=True).returncode
            if r not in (0, 255):
                return
    if name.endswith(".socket"):
        open(flag(name), "w").write("listening")
        return
    show(name, unit)
    line = [l for l in unit.splitlines() if l.startswith("ExecStart=/")][-1]
    open(flag(name), "w").write(line[len("ExecStart="):].split()[0])
if verb == "cat":
    unit = text(rest[0])
    sys.exit(1) if unit is None else print(unit)
elif verb == "try-restart":
    for name in rest:
        if os.path.exists(flag(name)):
            stop(name)
            start(name)
elif verb in ("stop", "start", "restart"):
    for name in rest:
        if verb != "start":
            stop(name)
        if verb != "stop":
            start(name)
    sys.exit(1 if bad else 0)
elif verb == "is-failed":
    sys.exit(0 if os.path.exists(os.path.join(lamp, "refuse-" + rest[0])) else 1)
elif verb == "is-active":
    if os.path.exists(os.path.join(lamp, "again-" + rest[0])):
        os.remove(os.path.join(lamp, "again-" + rest[0]))
        start(rest[0])
        print("activating")
        sys.exit(3)
    on = os.path.exists(flag(rest[0]))
    print("active" if on else "failed" if os.path.exists(os.path.join(lamp, "refuse-" + rest[0])) else "inactive")
    sys.exit(0 if on else 3)
elif verb == "show" and rest[1] == "MainPID":
    print(rest[2] if os.path.exists(flag(rest[2])) else 0)  # the name serves as the pid
elif verb == "show" and rest[1] == "ActiveEnterTimestamp":
    print("Tue 2026-12-22 20:00:00 +07" if os.path.exists(flag(rest[2])) else "")
elif verb == "show" and rest[1] == "Environment":
    print(" ".join(l.split("=", 1)[1] for l in text(rest[2]).splitlines() if l.startswith("Environment=")))
"""
STUBS = {
    "systemctl": SYSTEMCTL,
    "readlink": '#!/bin/sh\np=${1#/proc/}; cat "$LAMP/up/${p%/exe}"\n',
    "findmnt": "#!/bin/sh\necho rw,relatime\n",
    # The mind's journal as the lamp keeps it: what is left of it, in $LAMP/journal.
    "journalctl": '#!/bin/sh\ncat "$LAMP/journal" 2>/dev/null || true\n',
    "sha256sum": "#!/bin/sh\nexec python3 -c \"import hashlib,sys\nfor l in sys.stdin:\n h,n=l.split(); assert hashlib.sha256(open(n,'rb').read()).hexdigest()==h\"\n",
}


class OnTheLamp(unittest.TestCase):
    """The script itself, run whole against the stand-in."""

    def setUp(self):
        self.f = Fixture()
        self.lamp = os.path.join(self.f.dir, "lamp")
        for d in ("etc", "run", "up", "stubs", "mute"):
            os.makedirs(os.path.join(self.lamp, d))
        for name, body in STUBS.items():
            path = os.path.join(self.lamp, "stubs", name)
            with open(path, "w") as f:
                f.write(body)
            os.chmod(path, 0o755)
        # The lamp runs today's build: two programs B swaps and one it has no use for.
        for name in ("pai-world", "pai-voice", "pai-policy"):
            with open(os.path.join(self.lamp, "etc", name + ".service"), "w") as f:
                f.write((UNIT % (name, name[len("pai-"):], name)).replace("/opt/pai/", self.a_root() + "/"))
            self.systemctl("start", name)
        # A's voice folder: its binary, and what it reads beside it (a model, a library).
        voice = os.path.join(self.a_root(), "voice", "current")
        os.makedirs(voice)
        for name, data in (("pai-voice", "A's own voice"), ("smart-turn-v3.2-gpu.onnx", "a model"),
                           ("libonnxruntime.so", "a library")):
            with open(os.path.join(voice, name), "w") as f:
                f.write(data)

    def at(self, name):
        return os.path.join(self.lamp, name)

    def a_root(self):
        return os.path.join(self.lamp, "opt")

    def tearDown(self):
        self.f.close()

    def env(self):
        return dict(os.environ, LAMP=self.lamp, PATH=os.path.join(self.lamp, "stubs") + ":" + os.environ["PATH"])

    def systemctl(self, *args):
        return subprocess.run(["systemctl", *args], env=self.env(), check=False)

    def run_script(self, verb, extra=(), **sets):
        text = self.f.make(**sets)
        mute = " ".join(os.path.join(self.lamp, "mute", n) for n in ("voice.json", "gate.json"))
        for line, value in (("BIN=/opt/pai-brain-trial/bin", "BIN=" + os.path.join(self.lamp, "bin")),
                            ("U=/run/systemd/system", "U=" + os.path.join(self.lamp, "run")),
                            ('MUTE="/var/lib/pai/voice/mute/record.json /var/lib/pai-gate/mute.json"',
                             'MUTE="%s"' % mute),
                            ("MARK=/run/pai-b-arm", "MARK=" + os.path.join(self.lamp, "mark")),
                            ("RUNS=/opt/pai-brain-trial/runs", "RUNS=" + os.path.join(self.lamp, "runs")),
                            ("SKILLS=/var/lib/pai/skills", "SKILLS=" + self.at("skills")),
                            ("SDK=/usr/local/lib/pai/sdk-python", "SDK=" + self.at("sdk-python")),
                            ("SHOWN=/opt/pai-brain-trial/shown   # skills/ and sdk-python/ as shown; built, the names of the build's skills; was/, a person's own as B found them",
                             "SHOWN=" + self.at("shown")),
                            ("KEPT=/opt/pai-brain-trial/kept   # a person's skill that can't take its name on the lamp back, or was removed while B was on",
                             "KEPT=" + self.at("kept")),
                            ('PLACED="/var/lib/lampos-update/state.json /var/lib/pai-update/state.json"'
                             "   # the updater's record of the skills it placed",
                             'PLACED="%s"' % self.at("state.json")),
                            ("PROC=/proc", "PROC=" + self.at("proc")),
                            ("START_WAIT=60", "START_WAIT=1"),
                            ("A=/opt/pai   # A's parts, each in A/<part>/current/",
                             "A=" + os.path.join(self.lamp, "opt"))):
            self.assertEqual(text.count(line + "\n"), 1)
            text = text.replace(line + "\n", value + "\n")
        text = text.replace("ExecStart=%s/" % arm.BIN, "ExecStart=%s/" % os.path.join(self.lamp, "bin"))
        path = os.path.join(self.f.dir, "barm-steps.sh")
        with open(path, "w") as f:
            f.write(text)
        args = list(extra) if extra else [self.f.artifact]
        return subprocess.run(["sh", path, verb, *args], env=self.env(), capture_output=True, text=True)

    def running(self):
        up = os.path.join(self.lamp, "up")
        found = {}
        for name in sorted(os.listdir(up)):
            with open(os.path.join(up, name)) as f:
                found[name] = f.read()
        return found

    def test_on_swaps_adds_and_stops_and_back_returns_the_lamp(self):
        before = self.running()
        done = self.run_script("on", stop=("pai-policy",))
        self.assertEqual(done.returncode, 0, done.stderr)
        b = os.path.join(self.lamp, "bin")
        self.assertEqual(self.running(), {n: os.path.join(b, n) for n in ("pai-mind", "pai-voice", "pai-world")})
        checked = self.run_script("check", stop=("pai-policy",))
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        done = self.run_script("back", stop=("pai-policy",))
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.running(), before)
        self.assertEqual(os.listdir(os.path.join(self.lamp, "run")), [])

    def test_a_swapped_program_starts_with_the_lamps_line_or_with_the_builds(self):
        """A swap keeps the lamp's own arguments, so a setting the build changed doesn't reach the lamp.
        `--own-line` takes the build's for the programs it names, and only for them; `back` and an `on`
        without it bring the lamp's line again."""
        for name in ("world", "voice"):
            unit = UNIT % (name, name, "pai-" + name)
            self.f.unit(os.path.join("os", "deploy", "product"), "pai-" + name,
                        unit.replace("/run/pai-bus", "/run/pai-bus --speed 800 --id %H $POSES"))

        def lines():
            found = {}
            for name in ("pai-world", "pai-voice"):
                with open(os.path.join(self.lamp, "run", name + ".service.d", "zz-b-arm.conf")) as f:
                    found[name] = f.read().splitlines()[2].split("/bin/")[1]
            return found

        lamps = {n: n + " --bus-root /run/pai-bus" for n in ("pai-world", "pai-voice")}
        for own, expected in (((), lamps),
                              (("pai-world",), dict(lamps, **{"pai-world": lamps["pai-world"] + " --speed 800 --id %H $POSES"})),
                              ((), lamps)):
            done = self.run_script("on", own=own)
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertEqual(lines(), expected)
            self.assertEqual(self.run_script("check", own=own).returncode, 0)
        before = os.listdir(os.path.join(self.lamp, "etc"))
        self.assertEqual(self.run_script("back").returncode, 0)
        self.assertEqual(os.listdir(os.path.join(self.lamp, "run")), [])
        self.assertEqual(os.listdir(os.path.join(self.lamp, "etc")), before)

    def test_a_part_that_moved_brings_its_settings_and_its_folder_to_the_program_that_has_it_now(self):
        """The volume went from pai-actions to pai-voice: the voice takes its mixer and its folder from the
        build's own unit, and only those of its settings. `back` leaves nothing of it. A build that says
        nothing of them changes nothing for the voice."""
        def drop_in():
            with open(os.path.join(self.lamp, "run", "pai-voice.service.d", "zz-b-arm.conf")) as f:
                lines = f.read().splitlines()[3:]
            # The voice is shown the build's skills too: those two lines are the last.
            self.assertEqual([line.split("=")[0] for line in lines[-2:]], ["BindPaths", "BindReadOnlyPaths"])
            return lines[:-2]

        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertEqual(drop_in(), ["StateDirectory="])
        volume = ["StateDirectory=pai-output-caps", "StateDirectoryMode=0700",
                  "Environment=PAI_OUTPUT_CAPS_DIR=/var/lib/pai-output-caps", "Environment=PAI_MIXER_CARD=card",
                  "Environment=PAI_MIXER_CONTROL=Speaker"]
        unit = UNIT % ("the voice", "voice", "pai-voice")
        self.f.unit(os.path.join("os", "deploy", "product"), "pai-voice",
                    unit.replace("[Install]", "\n".join(["Environment=PAI_OTHER=on"] + volume + ["[Install]"])))
        done = self.run_script("on")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(drop_in(), volume)
        self.assertEqual(self.run_script("check").returncode, 0)
        self.assertEqual(self.run_script("back").returncode, 0)
        self.assertEqual(os.listdir(os.path.join(self.lamp, "run")), [])

    def test_a_program_whose_folder_went_lets_it_go(self):
        product = os.path.join("os", "deploy", "product")
        self.f.unit(product, "pai-actions")
        self.assertIn("\nStateDirectory=\n", arm.own_settings(self.f.root, "pai-actions"))
        self.f.unit(product, "pai-actions", "[Service]\nStateDirectory=pai-output-caps\n")
        self.assertIn("\nStateDirectory=pai-output-caps\n", arm.own_settings(self.f.root, "pai-actions"))
        self.assertEqual(arm.own_settings(self.f.root, "pai-world"), "")

    def test_the_services_know_the_private_room_as_the_build_says_it(self):
        product = os.path.join("os", "deploy", "product")
        self.f.unit(product, "pai-services")
        self.assertEqual(arm.own_settings(self.f.root, "pai-services"), "")
        self.f.unit(product, "pai-services", "[Service]\nEnvironment=PAI_SERVICES=on\nEnvironment=PAI_PRIVATE_ROOM=on\n")
        self.assertEqual(arm.own_settings(self.f.root, "pai-services"),
                         "  pai-services) cat <<'UNIT'\nEnvironment=PAI_PRIVATE_ROOM=on\nUNIT\n  ;;")

    def test_an_added_parts_socket_comes_and_goes_with_it(self):
        """pai-act starts each act by a socket of its own (contract 0.197): its two units go on with
        pai-act and run from B's folder, `check` sees the socket, and a later B that doesn't know it
        still takes it off."""
        before = self.running()
        with_act = dict(new=("pai-mind", "pai-act"))
        done = self.run_script("on", **with_act)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.running()["pai-act-run.socket"], "listening")
        with open(os.path.join(self.lamp, "run", "pai-act-run@.service")) as f:
            self.assertIn("ExecStart=%s/pai-act " % os.path.join(self.lamp, "bin"), f.read())
        checked = self.run_script("check", **with_act)
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.systemctl("stop", "pai-act-run.socket")
        self.assertIn("pai-act-run.socket is inactive", self.run_script("check", **with_act).stderr)
        self.assertIn("pai-act-run", self.run_script("on").stderr)
        done = self.run_script("back")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.running(), before)
        self.assertEqual(os.listdir(os.path.join(self.lamp, "run")), [])

    def test_on_copies_a_swapped_parts_a_folder_and_puts_bs_binary_on_top(self):
        """What the swapped voice reads beside its binary is copied from A's folder, and its own binary is
        B's (the PM's 05:05). A part whose A folder isn't there is said, and the switch goes on."""
        done = self.run_script("on")
        self.assertEqual(done.returncode, 0, done.stderr)
        b = os.path.join(self.lamp, "bin")
        for name, data in (("smart-turn-v3.2-gpu.onnx", "a model"), ("libonnxruntime.so", "a library"),
                           ("pai-voice", "binary pai-voice"), ("pai-same-voice", "binary pai-same-voice")):
            with open(os.path.join(b, name)) as f:
                self.assertEqual(f.read(), data, name)
        self.assertIn("pai-world: no A folder to copy beside it", done.stderr)
        self.assertEqual(self.run_script("back").returncode, 0)
        self.assertFalse(os.path.exists(b))

    def test_a_second_on_renames_a_newer_helper_over_a_running_one(self):
        """A helper the swapped voice has running can't be written in place ("Text file busy", Pipeline's
        08:57 on #12464): `on` copies A's to a new name and renames it over B's, so the file is a new one
        with A's current bytes, and nothing is left under the new name (the PM's 09:04 item 2)."""
        self.assertEqual(self.run_script("on").returncode, 0)
        b = os.path.join(self.lamp, "bin")
        helper = os.path.join(b, "libonnxruntime.so")
        old = os.stat(helper).st_ino
        a_helper = [os.path.join(r, "libonnxruntime.so") for r, _, files in os.walk(self.lamp)
                    if "libonnxruntime.so" in files and not r.startswith(b)]
        self.assertEqual(len(a_helper), 1, a_helper)
        with open(a_helper[0], "w") as f:
            f.write("a library, newer")
        again = self.run_script("on")
        self.assertEqual(again.returncode, 0, again.stderr)
        with open(helper) as f:
            self.assertEqual(f.read(), "a library, newer")
        self.assertNotEqual(os.stat(helper).st_ino, old)
        self.assertEqual([n for n in os.listdir(b) if n.endswith(".b-arm-new")], [])
        self.assertEqual(self.run_script("back").returncode, 0)

    def test_the_builds_skills_and_sdk_are_shown_in_place_of_the_lamps_and_go_with_b(self):
        """The programs that read the two folders see the build's while B is on. The lamp's own folders keep
        every byte: its updater looks after them, and undid files put there by hand (25 Dec 2026)."""
        def put(path, text):
            os.makedirs(os.path.dirname(self.at(path)), exist_ok=True)
            with open(self.at(path), "w") as f:
                f.write(text)
        def tree(name):
            return {os.path.relpath(os.path.join(d, n), self.lamp): open(os.path.join(d, n)).read()
                    for d, _, names in os.walk(self.at(name)) for n in names}
        put("skills/faq/skill.toml", "the lamp's old faq")
        put("skills/faq/old.toml", "gone from the build's")
        put("skills/dance/skill.toml", "the product's once")
        put("skills/wind-down/skill.toml", "the product's once, placed in its old folder")
        put("skills/good-morning/skill.toml", "made by a person")
        put("skills/store-key.pub", "a key")
        put("sdk-python/lampos/__init__.py", "the lamp's old SDK")
        put("state.json", '{"settings":{"%s/faq/skill.toml":"1","%s/dance/skill.toml":"2",'
            '"/var/lib/lampOS/skills/wind-down/skill.toml":"3"}}' % ((self.at("skills"),) * 2))
        before = {n: tree(n) for n in ("skills", "sdk-python")}
        for name in ("pai-tasks", "pai-hermes-gateway", "pai-skills-manage@"):
            with open(os.path.join(self.lamp, "etc", name + ".service"), "w") as f:
                f.write(UNIT % (name, name[len("pai-"):], name))
        for name in ("pai-tasks", "pai-hermes-gateway"):
            self.systemctl("start", name)
        started = self.running()
        on = self.run_script("on")
        self.assertEqual(on.returncode, 0, on.stdout + on.stderr)
        self.assertIn("left out, no longer the product's: dance wind-down", on.stdout)
        seen = os.path.join("proc", "pai-hermes-gateway", "root") + self.at("skills")
        self.assertEqual(sorted(os.listdir(self.at(seen))), ["faq", "good-morning", "store-key.pub"])
        self.assertEqual(sorted(os.listdir(os.path.join(self.at(seen), "faq"))), ["moves", "scripts", "skill.toml"])
        with open(os.path.join(self.at(seen), "faq", "skill.toml")) as f:
            self.assertEqual(f.read(), "the build's faq")
        with open(self.at("run/pai-skills-manage@.service.d/zz-b-arm.conf")) as f:
            self.assertIn("BindPaths=%s:%s\n" % (self.at("shown/skills"), self.at("skills")), f.read())
        check = self.run_script("check")
        self.assertEqual(check.returncode, 0, check.stdout + check.stderr)
        self.assertIn("pai-hermes-gateway: has the build's skills and SDK", check.stdout)
        self.assertEqual({n: tree(n) for n in before}, before)
        # One started without its lines sees the lamp's folder, and check says so.
        shutil.rmtree(self.at("proc/pai-tasks"))
        check = self.run_script("check")
        self.assertEqual(check.returncode, 1)
        self.assertIn("pai-tasks doesn't have the build's skills and SDK", check.stderr)
        # A skill made while B is on is the person's: it stays when B goes, and through a second `on`.
        put("shown/skills/tea-time/skill.toml", "made while B was on")
        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertIn("tea-time", os.listdir(self.at("shown/skills")))
        put("shown/skills/tea-two/skill.toml", "made after it")
        back = self.run_script("back")
        self.assertEqual(back.returncode, 0, back.stdout + back.stderr)
        after = tree("skills")
        self.assertEqual(after.pop("skills/tea-time/skill.toml"), "made while B was on")
        self.assertEqual(after.pop("skills/tea-two/skill.toml"), "made after it")
        self.assertEqual({"skills": after, "sdk-python": tree("sdk-python")}, before)
        self.assertEqual(self.running(), started)
        self.assertEqual([n for n in os.listdir(self.at("run"))], [])
        self.assertFalse(os.path.exists(self.at("shown")))
        self.assertFalse(os.path.exists(self.at("proc/pai-hermes-gateway")))

    def test_what_a_person_changed_or_removed_while_b_was_on_is_so_on_the_lamp_after(self):
        """Their own skills only. Nothing of theirs is deleted: what can't have its name is put beside, and said."""
        def put(path, text):
            os.makedirs(os.path.dirname(self.at(path)), exist_ok=True)
            with open(self.at(path), "w") as f:
                f.write(text)
        def read(path):
            with open(self.at(path)) as f:
                return f.read()
        for name in ("same", "changed", "removed", "both"):
            put("skills/%s/skill.toml" % name, "before")
        put("skills/dance/skill.toml", "the product's once")
        put("state.json", '{"settings":{"%s/dance/skill.toml":"2"}}' % self.at("skills"))
        self.assertEqual(self.run_script("on").returncode, 0)
        put("shown/skills/changed/skill.toml", "changed")
        put("shown/skills/both/skill.toml", "changed")
        put("skills/both/skill.toml", "changed on the lamp too")
        put("shown/skills/dance/skill.toml", "a person's dance")
        shutil.rmtree(self.at("shown/skills/removed"))
        back = self.run_script("back")
        self.assertEqual(back.returncode, 0, back.stdout + back.stderr)
        self.assertEqual(sorted(os.listdir(self.at("skills"))), ["both", "changed", "dance", "same"])
        self.assertEqual([read("skills/%s/skill.toml" % n) for n in ("both", "changed", "dance", "same")],
                         ["changed on the lamp too", "changed", "the product's once", "before"])
        self.assertEqual({n: read("kept/%s/skill.toml" % n) for n in sorted(os.listdir(self.at("kept")))},
                         {"both.1": "changed", "changed.1": "before", "dance.1": "a person's dance",
                          "removed.1": "before"})
        self.assertIn("skill changed, changed while B was on: kept on the lamp", back.stdout)
        self.assertIn("skill removed, removed while B was on", back.stdout)

    def test_a_shown_folder_of_an_earlier_script_keeps_as_before(self):
        """Tonight's script kept no copy of a person's own: one unchanged is left alone, a new one is kept."""
        os.makedirs(self.at("skills/mine"))
        self.assertEqual(self.run_script("on").returncode, 0)
        shutil.rmtree(self.at("shown/was"))
        os.makedirs(self.at("shown/skills/new"))
        self.assertEqual(self.run_script("back").returncode, 0)
        self.assertEqual(sorted(os.listdir(self.at("skills"))), ["mine", "new"])
        self.assertFalse(os.path.exists(self.at("kept")))

    def test_with_no_record_of_the_updaters_every_skill_the_build_lacks_is_kept(self):
        os.makedirs(self.at("skills/dance"))
        on = self.run_script("on")
        self.assertEqual(on.returncode, 0, on.stdout + on.stderr)
        self.assertIn("no record of the skills the updater placed", on.stderr)
        self.assertEqual(sorted(os.listdir(self.at("shown/skills"))), ["dance", "faq"])

    def test_a_carried_archive_that_is_not_the_builds_changes_nothing(self):
        text = self.run_script("on", extra=(self.f.dir,))
        self.assertNotEqual(text.returncode, 0)
        self.assertEqual(os.listdir(self.at("run")), [])

    def test_previous_puts_the_b_before_this_one_back_in_one_step(self):
        """B1 on, then B2 with one more part, then B2's `previous`: B1's set runs again, from the trial
        folder, never A's; and with no B before, `previous` changes nothing (the PM's 05:58)."""
        alone = self.run_script("previous")
        self.assertEqual(alone.returncode, 1)
        self.assertIn("no previous B to go back to", alone.stderr)
        b = os.path.join(self.lamp, "bin")
        self.assertEqual(self.run_script("on").returncode, 0)
        b1 = self.running()
        for n in ("pai-mind", "pai-voice", "pai-world"):
            self.assertEqual(b1[n], os.path.join(b, n))
        two = self.run_script("on", new=("pai-mind", "pai-thought"))
        self.assertEqual(two.returncode, 0, two.stderr)
        self.assertIn("pai-thought", self.running())
        back = self.run_script("previous", new=("pai-mind", "pai-thought"))
        self.assertEqual(back.returncode, 0, back.stdout + back.stderr)
        self.assertIn("the previous B is on", back.stdout)
        self.assertEqual(self.running(), b1)
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertEqual(self.run_script("back").returncode, 0)

    def test_a_program_that_comes_up_at_its_second_start_doesnt_stop_the_build_halfway(self):
        """25 Dec 2026: the body gave up at its first read, and the build's own programs stayed the old ones."""
        open(os.path.join(self.lamp, "late-pai-world"), "w").close()
        done = self.run_script("on")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("pai-world came up at a later try, after 1 s", done.stdout)
        self.assertEqual(self.running()["pai-mind"], os.path.join(self.lamp, "bin", "pai-mind"))
        self.assertEqual(self.run_script("check").returncode, 0)

    def test_a_program_that_stays_down_still_ends_it(self):
        open(os.path.join(self.lamp, "refuse-pai-world"), "w").close()
        done = self.run_script("on")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("pai-world failed to start", done.stderr)
        self.assertNotIn("pai-mind", self.running())

    def test_previous_takes_a_named_script_that_kept_no_record(self):
        """A script from before the record (tonight's 06:30 build) is named with its DIR: `previous SCRIPT
        DIR` puts it on in one step from the B after it."""
        self.assertEqual(self.run_script("on").returncode, 0)
        b1 = self.running()
        first = os.path.join(self.f.dir, "b1-steps.sh")
        shutil.copy(os.path.join(self.f.dir, "barm-steps.sh"), first)
        shutil.rmtree(os.path.join(self.lamp, "runs"))
        self.assertEqual(self.run_script("on", new=("pai-mind", "pai-thought")).returncode, 0)
        named = self.run_script("previous", new=("pai-mind", "pai-thought"), extra=(first, self.f.artifact))
        self.assertEqual(named.returncode, 0, named.stdout + named.stderr)
        self.assertEqual(self.running(), b1)
        self.assertEqual(self.run_script("back").returncode, 0)

    def test_the_new_voice_takes_the_old_ones_place_and_gives_it_back(self):
        before = self.running()
        sets = {"swap": ("pai-world",), "new": (*arm.NEW_VOICE, *arm.VOICE_NEW, "pai-mind"), "stop": ("pai-policy", "pai-voice")}
        for _ in range(2):  # a second `on` too
            done = self.run_script("on", **sets)
            self.assertEqual(done.returncode, 0, done.stderr)
            b = os.path.join(self.lamp, "bin")
            self.assertEqual(self.running(), {n: os.path.join(b, arm.PROGRAMS.get(n, n))
                                              for n in (*arm.NEW_VOICE, *arm.VOICE_NEW, "pai-mind", "pai-world")})
            checked = self.run_script("check", **sets)
            self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        # From the old voice's build to this one and back to it, with no A between.
        self.assertEqual(self.run_script("back", **sets).returncode, 0)
        self.assertEqual(self.running(), before)
        self.assertEqual(os.listdir(os.path.join(self.lamp, "run")), [])
        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertEqual(self.run_script("on", **sets).returncode, 0)
        self.assertNotIn("pai-voice", self.running())
        self.assertEqual(self.run_script("back", **sets).returncode, 0)
        self.assertEqual(self.running(), before)

    def test_the_new_hearing_gets_the_plain_microphone_from_the_builds_ears(self):
        said = arm.own_settings(arm.ROOT, "pai-ears")
        self.assertIn("\nEnvironment=PAI_BUS_AUDIO=on\n", said)
        made = {}
        make = arm.make
        arm.make = lambda _artifact, _root, swap, new, _tools, stop, _own: made.update(swap=swap, new=new, stop=stop) or ""
        try:
            for more in ([], ["--new-voice"]):
                self.assertEqual(arm.main([self.f.artifact, *more, "--out", os.path.join(self.f.dir, "made")]), 0)
                self.assertEqual("pai-ears" in made["swap"], bool(more))
                self.assertEqual("pai-voice" in made["stop"], bool(more))
                self.assertEqual("pai-setup-settings" in made["new"], bool(more))
        finally:
            arm.make = make

    def test_the_voice_is_given_the_bus_way_and_no_other(self):
        self.assertEqual(self.run_script("on").returncode, 0)
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("PAI_SECOND_AGENT_URL=bus:voice/say\n", checked.stdout)
        self.assertNotIn("http://127.0.0.1", checked.stdout)
        self.assertEqual(self.run_script("back").returncode, 0)
        self.assertEqual(os.listdir(os.path.join(self.lamp, "run")), [])
        with self.assertRaises(SystemExit):
            arm.main([self.f.artifact, "--hear", "door"])

    def journal(self, *lines):
        with open(os.path.join(self.lamp, "journal"), "w") as f:
            f.write("".join(line + "\n" for line in lines))

    def test_check_takes_a_swapped_unit_its_own_condition_holds_off(self):
        """pai-bridge's unit has an ExecCondition (Connect SDK on), so with it off systemd skips its
        start and it stays inactive: that is a good B, and check says so (blue's HOLD on #12533).
        With the condition met, an inactive unit still fails the check."""
        cond = os.path.join(self.lamp, "condition")
        with open(cond, "w") as f:
            f.write("#!/bin/sh\nexit 1\n")
        os.chmod(cond, 0o755)
        world = os.path.join(self.lamp, "etc", "pai-world.service")
        with open(world) as f:
            text = f.read()
        with open(world, "w") as f:
            f.write(text.replace("[Service]\n", "[Service]\nExecCondition=%s\n" % cond, 1))
        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertNotIn("pai-world", self.running())
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("pai-world      skipped: its ExecCondition says it is off on this lamp\n", checked.stdout)
        with open(cond, "w") as f:
            f.write("#!/bin/sh\nexit 0\n")
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 1)
        self.assertIn("B is not fully on: pai-world is inactive, not active\n", checked.stderr)
        self.assertEqual(self.run_script("back").returncode, 0)

    def test_check_says_why_it_fails(self):
        self.run_script("on", stop=("pai-policy",))
        with open(os.path.join(self.lamp, "up", "pai-policy"), "w") as f:
            f.write("/opt/pai/policy/current/pai-policy")
        self.systemctl("stop", "pai-world")
        checked = self.run_script("check", stop=("pai-policy",))
        self.assertEqual(checked.returncode, 1)
        self.assertIn("B is not fully on: pai-world is inactive, not active\n", checked.stderr)
        self.assertIn("B is not fully on: pai-policy is active, though B stops it\n", checked.stderr)
        # Every failing line has its reason, and no bare verdict is added after them.
        self.assertNotIn("B is not fully on\n", checked.stderr)

    def test_a_mind_whose_start_left_the_journal_is_read_by_its_newest_answer(self):
        """A lamp's journal keeps under an hour: on a mind up longer, its start's word on the
        model is gone. The check reads the unit and the newest answer, and does not fail."""
        self.assertEqual(self.run_script("on").returncode, 0)
        answered = "pai-mind: line h-18d2a.1f3-7: said; first words 812 ms, the end 2140 ms after it came; 1 acts"
        self.journal("pai-mind: decision 7 for pai-voice: said 1, quiet 0", answered)
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("pai-mind: up since Tue 2026-12-22 20:00:00 +07; no word on its model in the journal\n", checked.stdout)
        # The voice's own lines carry their ids too.
        made = "pai-mind: line voice-18d2b.1f3-2: said; first words none, the end 90 ms after it came; 0 acts"
        self.journal(answered, made)
        self.assertIn(made + "\n", self.run_script("check").stdout)
        self.assertIn(answered + "\n", checked.stdout)
        self.assertNotIn("has not answered", checked.stdout)
        self.journal()
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("pai-mind: no answer in the journal yet\n", checked.stdout)

    def mute(self, name, text):
        with open(os.path.join(self.lamp, "mute", name), "w") as f:
            f.write(text)

    def test_the_mute_is_noted_at_on_and_said_by_check_and_back_clears_the_note(self):
        """B going on changes no mute: check says the mute beside the one B found. A person
        may mute while B is on, so a change is said and never fails the check."""
        self.mute("voice.json", '{"muted": false}')
        self.assertEqual(self.run_script("on").returncode, 0)
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("mute: open, as B found it\n", checked.stdout)
        self.mute("gate.json", '{"muted": true, "sleep": false, "muted_by": "button"}')
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("mute: muted; B found it open\n", checked.stdout)
        # A second on keeps the first one's note: the mute as A had it.
        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertIn("mute: muted; B found it open\n", self.run_script("check").stdout)
        self.assertEqual(self.run_script("back").returncode, 0)
        self.assertFalse(os.path.exists(os.path.join(self.lamp, "mark")))

    def test_a_running_voices_restart_guard_is_no_mute(self):
        """A running voice's record says muted, with a marker naming it, so a crash comes back
        closed. Without the marker, or with one that names another record, it's a person's."""
        guard = '{"version":1,"clock_id":"b-1","muted":true,"through_us":57}'
        self.mute("voice.json", guard)
        self.mute("voice.json.restart-guard", "b-1\n57\n")
        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertIn("mute: open, as B found it\n", self.run_script("check").stdout)
        self.mute("gate.json", '{"muted":true,"sleep":false}')
        self.assertIn("mute: muted; B found it open\n", self.run_script("check").stdout)
        os.remove(os.path.join(self.lamp, "mute", "gate.json"))
        for marker in ("b-1\n5\n", "b-2\n57\n", ""):
            self.mute("voice.json.restart-guard", marker)
            self.assertIn("mute: muted; B found it open\n", self.run_script("check").stdout, marker)
        os.remove(os.path.join(self.lamp, "mute", "voice.json.restart-guard"))
        self.assertIn("mute: muted; B found it open\n", self.run_script("check").stdout)
        self.mute("voice.json", guard[:-1] + ',"reason":"sleep"}')
        self.assertIn("mute: asleep; B found it open\n", self.run_script("check").stdout)

    def test_the_mute_word_is_the_strongest_record(self):
        self.mute("voice.json", '{"muted": true, "sleep": true}')
        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertIn("mute: asleep, as B found it\n", self.run_script("check").stdout)
        self.mute("gate.json", '{"muted":true,"sleep":false}')
        self.assertIn("mute: muted; B found it asleep\n", self.run_script("check").stdout)
        os.remove(os.path.join(self.lamp, "mute", "voice.json"))
        os.chmod(os.path.join(self.lamp, "mute", "gate.json"), 0)
        if os.geteuid() != 0:  # root reads it anyway
            self.assertIn("mute: muted; B found it asleep\n", self.run_script("check").stdout)

    def test_check_reads_the_streams_model_and_newest_step(self):
        sets = dict(new=("pai-mind", "pai-thought"))
        self.assertEqual(self.run_script("on", **sets).returncode, 0)
        self.journal("pai-thought: its model answers (HTTP 200)",
                     "pai-thought: step s-41: a change (hearing/line); 2 actions, 610 ms",
                     "pai-thought: step s-42: the clock; 0 actions, 580 ms")
        checked = self.run_script("check", **sets)
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("pai-thought: its model answers (HTTP 200)\n", checked.stdout)
        self.assertIn("pai-thought: step s-42: the clock; 0 actions, 580 ms\n", checked.stdout)
        self.journal("pai-thought: its model answers (HTTP 200)")
        checked = self.run_script("check", **sets)
        self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)
        self.assertIn("pai-thought: no step in the journal yet\n", checked.stdout)
        self.journal("pai-thought: its model can't be reached: HTTP 503")
        checked = self.run_script("check", **sets)
        self.assertEqual(checked.returncode, 1)
        self.assertIn("B is not fully on: the stream can't reach its model\n", checked.stderr)
        self.systemctl("stop", "pai-thought")
        checked = self.run_script("check", **sets)
        self.assertIn("B is not fully on: pai-thought is not running; its last word: "
                      "pai-thought: its model can't be reached: HTTP 503\n", checked.stderr)

    def test_a_set_without_the_stream_reads_no_step(self):
        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertNotIn("pai-thought", self.run_script("check").stdout)

    def test_check_fails_when_the_mind_cannot_reach_its_model(self):
        self.assertEqual(self.run_script("on").returncode, 0)
        self.journal("pai-mind: its model answers (HTTP 200)", "pai-mind: its model can't be reached: HTTP 503")
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 1)
        self.assertIn("pai-mind: its model can't be reached: HTTP 503\n", checked.stdout)
        self.assertIn("B is not fully on: the mind can't reach its model\n", checked.stderr)

    def test_a_stopped_program_stays_down_when_something_starts_it(self):
        self.run_script("on", stop=("pai-policy",))
        self.systemctl("restart", "pai-policy")
        self.assertNotIn("pai-policy", self.running())

    def test_check_fails_when_a_stopped_program_runs(self):
        self.run_script("on", stop=("pai-policy",))
        with open(os.path.join(self.lamp, "up", "pai-policy"), "w") as f:
            f.write("/opt/pai/policy/current/pai-policy")
        self.assertEqual(self.run_script("check", stop=("pai-policy",)).returncode, 1)

    def test_a_program_the_last_build_swapped_can_be_stopped_by_this_one(self):
        self.assertEqual(self.run_script("on").returncode, 0)
        self.assertEqual(self.run_script("on", swap=("pai-voice",), stop=("pai-world",)).returncode, 0)
        self.assertNotIn("pai-world", self.running())

    def test_a_stopped_program_the_lamp_does_not_have_is_passed_over(self):
        done = self.run_script("on", stop=("pai-gone",))
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("pai-gone: not on this lamp", done.stdout)
        self.assertIn("pai-gone: not on this lamp", self.run_script("check", stop=("pai-gone",)).stdout)
        self.assertEqual(self.run_script("back", stop=("pai-gone",)).returncode, 0)

    def test_back_fails_and_names_a_program_that_does_not_start_again(self):
        for name in ("pai-policy", "pai-world"):  # one stopped, one swapped
            self.run_script("on", stop=("pai-policy",))
            refuse = os.path.join(self.lamp, "refuse-" + name)
            open(refuse, "w").close()
            done = self.run_script("back", stop=("pai-policy",))
            self.assertEqual(done.returncode, 1)
            self.assertIn("did not start: %s\n" % name, done.stderr)
            self.assertNotIn("A is back", done.stdout)
            # The rest of A is back all the same, and nothing of B is left.
            self.assertEqual(self.running()["pai-voice"], os.path.join(self.a_root(), "voice", "current", "pai-voice"))
            self.assertEqual(os.listdir(os.path.join(self.lamp, "run")), [])
            self.assertFalse(os.path.exists(os.path.join(self.lamp, "bin")))
            os.remove(refuse)

    def test_a_program_only_the_last_build_names_is_refused_and_back_clears_it(self):
        before = self.running()
        last = dict(swap=("pai-world", "pai-voice"), new=("pai-mind", "pai-other"), stop=("pai-policy",))
        self.f.unit(os.path.join("os", "deploy", "product"), "pai-other")
        self.assertEqual(self.run_script("on", **last).returncode, 0)
        during = self.running()
        this = dict(swap=("pai-voice",), new=("pai-mind",))
        done = self.run_script("on", **this)
        self.assertEqual(done.returncode, 1)
        for name in ("pai-other", "pai-policy", "pai-world"):
            self.assertIn(name, done.stderr)
        self.assertEqual(self.running(), during)
        self.assertEqual(self.run_script("check", **this).returncode, 1)
        done = self.run_script("back", **this)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(self.running(), before)
        self.assertEqual(os.listdir(os.path.join(self.lamp, "run")), [])
        self.assertEqual(self.run_script("on", **this).returncode, 0)


class TheRepo(unittest.TestCase):
    def test_the_default_set_has_its_units_here(self):
        """Every default swapped program has a product unit, and every added part a unit
        that starts it from the lamp's folder, so a unit change shows here first."""
        for name in arm.SWAP:
            arm.unit_file(arm.ROOT, name)
        for name in arm.STOP:
            # A program Brain v3 removed (#11999) has no unit here any more.
            self.assertRaises(arm.Refused, arm.unit_file, arm.ROOT, name)
        for name in arm.NEW + arm.NEW_VOICE + arm.VOICE_NEW:
            self.assertIn("ExecStart=%s/%s" % (arm.BIN, arm.PROGRAMS.get(name, name)), arm.unit_text(arm.ROOT, name))
            for socket in arm.SOCKETS.get(name, []):
                (_, listens), (_, runs) = arm.socket_texts(arm.ROOT, socket, name)
                self.assertIn("ListenStream=/run/%s/" % socket, listens)
                self.assertIn("ExecStart=%s/%s " % (arm.BIN, name), runs)

    def test_the_ring_is_pai_lights_once_the_old_voice_is_gone(self):
        """One program draws the ring: the old voice while it is there, then pai-light, or it stays dark."""
        start = "ExecStart=%s/pai-light --bus-root /run/pai-bus" % arm.BIN
        beside, alone = arm.unit_text(arm.ROOT, "pai-light"), arm.taking_over(arm.ROOT, "pai-light")
        self.assertEqual([l for l in beside.split("\n") if l.startswith("ExecStart=")], [start])
        self.assertEqual([l for l in alone.split("\n") if l.startswith("ExecStart=")][-2:],
                         ["ExecStart=", start + " --draws 30"])
        unit, service = alone.split("[Service]")
        self.assertIn("Conflicts=pai-voice.service", unit)
        self.assertIn("Environment=PAI_LIGHT_KEEP=on", service.split("[Install]")[0])
        self.assertEqual([l for l in beside.split("\n") if l not in alone.split("\n")], [])
        # What the voice's own unit has of the ring's settings, this one has too.
        with open(arm.unit_file(arm.ROOT, "pai-voice")) as f:
            voice = f.read()
        for line in service.split("\n"):
            if line.startswith("Environment="):
                self.assertIn("\n" + line + "\n", voice)
        self.assertRaises(arm.Refused, arm.with_lines, "[Unit]\n[Install]", "[Service]\nUser=pai")

    def test_every_program_that_takes_an_added_parts_asks_runs_from_b(self):
        """A program whose code names the unit of a part that asks (pai-mind.service or
        pai-thought.service: a caller it admits) is swapped or added: today's build of it has no
        such caller and refuses every ask, as pai-tasks did the mind's agent tasks (#11875). Only
        the askers: pai-cloud's crash reports name every part's unit, and take no ask. Only a
        lamp's programs count, those with a unit as the arm finds it: pai-sim's stand-ins take the
        asks off the lamp."""
        crates = os.path.join(arm.ROOT, "os", "crates")
        takers = {}
        for crate in sorted(os.listdir(crates)):
            for top, _, files in os.walk(os.path.join(crates, crate, "src")):
                for file in files:
                    if not file.endswith(".rs"):
                        continue
                    with open(os.path.join(top, file), encoding="utf-8") as f:
                        code = f.read()
                    for part in ("pai-mind", "pai-thought"):
                        # pai-cloud's reports name every product unit and take no ask (the docstring).
                        if crate != "cloud" and part != "pai-" + crate and '"%s.service"' % part in code:
                            takers.setdefault("pai-" + crate, set()).add(part)
        self.assertIn("pai-mind", takers.get("pai-actions", ()), "the search finds today's takers")

        def on_the_lamp(name):
            try:
                return bool(arm.unit_file(arm.ROOT, name))
            except arm.Refused:
                return False

        # pai-act names pai-mind.service only as the server it asks (`mind/moment`'s answer is
        # taken from the mind alone), as pai-cloud names units and takes no ask: it is an asker, and
        # it enters the arm with pai-choice's exit, in one switch (#12548), never before it.
        # pai-setup's keys helper only restarts pai-mind.service when a model key changes.
        askers = {"pai-act", "pai-setup"}
        lamp = {name: sorted(parts) for name, parts in takers.items()
                if on_the_lamp(name) and name not in askers}
        self.assertEqual({n: p for n, p in lamp.items() if n not in arm.SWAP + arm.NEW + arm.NEW_VOICE}, {})

    def test_no_decider_runs_in_b(self):
        """Today's pai-policy is kept down, never swapped, and no choice is added: each part
        takes its own action from the stream's step (23 Dec 2026), so a decider beside them
        would carry each action out twice."""
        self.assertNotIn("pai-choice", arm.SWAP + arm.NEW)
        # The shared action layer carries the step's acts out in its place, once.
        self.assertIn("pai-act", arm.NEW)
        self.assertIn("pai-policy", arm.STOP)
        self.assertNotIn("pai-policy", arm.SWAP + arm.NEW)


if __name__ == "__main__":
    unittest.main(verbosity=2)
