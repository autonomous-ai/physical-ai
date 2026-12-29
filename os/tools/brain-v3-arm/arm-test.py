#!/usr/bin/env python3
"""The B arm script maker's own tests: python3 -B -I os/tools/brain-v3-arm/arm-test.py"""

import hashlib
import importlib.util
import json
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

UNIT = """# A comment
[Unit]
Description=%s
[Service]
ExecStart=/opt/pai/%s/current/%s --bus-root /run/pai-bus
[Install]
WantedBy=pai.target
"""
MODEL = b"a model"
RUST = """
pub const RETIRED: &[(&str, &[&str])] = &[
    // "pai-tasks.service" is not one of them
    ("pai-voice.service", &["/opt/pai/voice"]),
    (
        "pai-policy.service",
        &["/opt/pai/policy", "/var/lib/pai-policy"],
    ),
];
pub const BESIDE: &[(&str, &[&str])] = &[("pai-hear", &["pai-turn-end"])];
pub const BESIDE_IF_CARRIED: &[(&str, &[&str])] = &[
    ("pai-body", &["pai-body-measure"]),
];
    skill_file!("faq", "skill.toml"),
    skill_file!("faq", "moves/nod.json"),
    // skill_file!("not-yet", "skill.toml"),
    core_brief!("faq"),
"""
PROGRAMS = ("pai-world", "pai-hear", "pai-turn-end", "pai-mind", "pai-thought", "pai-act", "pai-tasks", "pai-setup",
            "pai-body", "pai-body-measure", "pai-bus", "pai-other")
# What runs once this build is on, and the program of each.
RUNS = {"pai-world": "pai-world", "pai-hear": "pai-hear", "pai-mind": "pai-mind", "pai-thought": "pai-thought",
        "pai-act": "pai-act", "pai-tasks": "pai-tasks", "pai-setup-settings": "pai-setup"}


class Fixture:
    """A small build: its artifact, and its repo as far as the switch reads it."""

    def __init__(self):
        self.dir = tempfile.mkdtemp()
        self.artifact = os.path.join(self.dir, "artifact")
        self.root = os.path.join(self.dir, "repo")
        os.makedirs(self.artifact)
        self.programs(*PROGRAMS)
        with open(os.path.join(self.artifact, "TREE"), "w") as f:
            f.write("ab" * 20 + "\n")
        for name in ("pai-world", "pai-hear", "pai-mind", "pai-thought", "pai-act", "pai-tasks", "pai-body"):
            self.unit(name)
        self.unit("pai-setup-settings", UNIT % ("the yeses", "setup", "pai-setup settings"))
        self.unit("pai-setup-recover", (UNIT % ("at boot", "setup", "pai-setup recover")).replace("pai.target", "multi-user.target"))
        self.unit("pai-act-run@", "[Service]\nExecStart=/opt/pai/act/current/pai-act one\n")
        self.unit("lamp-update", "[Service]\nExecStart=/opt/lampOS/update/current/lamp-update serve\n[Install]\nWantedBy=multi-user.target\n")
        self.write(os.path.join(arm.PRODUCT, "lamp-update.timer"), "[Timer]\nOnBootSec=1\n[Install]\nWantedBy=timers.target\n")
        self.write(os.path.join(arm.PRODUCT, "pai-act-run.socket"), "[Socket]\nListenStream=/run/x\nAccept=yes\n[Install]\nWantedBy=sockets.target\n")
        self.write(os.path.join(arm.PRODUCT, "pai.target"), "[Unit]\nDescription=the lamp\n")
        self.write(os.path.join(arm.PRODUCT, "exit-note.conf"), "[Service]\n")
        self.write(os.path.join(arm.PRODUCT, "pai.conf"), "d /run/pai-pictures 0700 pai pai -\n")
        self.write(os.path.join(arm.PRODUCT, "models.json"), json.dumps({"models": [
            {"path": "/opt/pai/hear/current/turn.onnx", "sha256": hashlib.sha256(MODEL).hexdigest(), "url": "https://x"}]}))
        # What the build brings beside its programs, by the updater's own lists.
        self.write(arm.INSTALL, RUST)
        self.write("skills/faq/skill.toml", "the build's faq")
        self.write("skills/faq/moves/nod.json", "{}")
        self.write("skills/faq/tests/test.toml", "stays in the repo")
        self.write(os.path.join(arm.BRIEFS, "faq.py"), "the build's brief")
        self.write(arm.SDK_LIST, """pub const FILES: &[(&str, &[u8])] = &[
    ("pai/__init__.py", include_bytes!("../../../../sdk/python/src/pai/__init__.py")),
];
""")
        self.write("sdk/python/src/pai/__init__.py", "the build's SDK")

    def programs(self, *names, more=""):
        sums = []
        for name in names:
            data = ("binary " + name + more).encode()
            with open(os.path.join(self.artifact, name), "wb") as f:
                f.write(data)
            sums.append("%s  %s\n" % (hashlib.sha256(data).hexdigest(), name))
        with open(os.path.join(self.artifact, "SHA256SUMS"), "w") as f:
            f.writelines(sums)

    def write(self, path, text):
        path = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)

    def unit(self, name, text=None):
        self.write(os.path.join(arm.PRODUCT, name + ".service"), text if text is not None else UNIT % (name, name[len("pai-"):], name))

    def drop(self, name):
        os.remove(os.path.join(self.root, arm.PRODUCT, name))

    def make(self, take=(), leave=None, home=False, arm_off=False):
        if home:
            return arm.plan(self.artifact, self.root, take, leave, home=True)[0]
        return arm.make(self.artifact, self.root, take, leave, arm_off=arm_off)

    def carried(self, name):
        with tarfile.open(os.path.join(self.artifact, "carried.tar")) as tar:
            return tar.extractfile(name).read().decode()

    def close(self):
        shutil.rmtree(self.dir)


class Made(unittest.TestCase):
    def setUp(self):
        self.f = Fixture()

    def tearDown(self):
        self.f.close()

    def test_the_script_is_the_builds_own_lists_and_parses(self):
        text = self.f.make()
        self.assertIn('STOP="pai-voice pai-policy"', text)
        self.assertIn('PARTS="act:pai-act hear:pai-hear,pai-turn-end mind:pai-mind setup:pai-setup tasks:pai-tasks '
                      'thought:pai-thought world:pai-world"', text)
        self.assertIn("(DIR holds the 9 binaries from the artifact and carried.tar)", text)
        self.assertIn("from the artifact of tree " + "ab" * 20, text)
        self.assertNotRegex(text, r"@[A-Z]+@")
        path = os.path.join(self.f.dir, "barm-steps.sh")
        with open(path, "w") as f:
            f.write(text)
        subprocess.run(["sh", "-n", path], check=True)

    def test_each_sum_is_the_artifacts_and_only_what_goes_on_is_pinned(self):
        text = self.f.make()
        for name in (*RUNS.values(), "pai-bus", "pai-turn-end"):
            self.assertIn("%s  %s\n" % (hashlib.sha256(("binary " + name).encode()).hexdigest(), name), text)
        self.assertNotIn("pai-other", text)

    def test_the_whole_unit_goes_and_beside_it_its_own_line_and_what_it_is_shown(self):
        """A lamp's unit with a new start line lacks the build's settings (Pipeline's 17:46, #12992)."""
        text = (UNIT % ("w", "world", "pai-world")).replace("[Install]", "Environment=PAI_NEW=on\nLoadCredential=name:/etc/x\n[Install]")
        self.f.unit("pai-world", text)
        self.f.make()
        self.assertEqual(self.f.carried("units/pai-world.service"), text)
        drop_in = self.f.carried("units/pai-world.service.d/zz-b-arm.conf")
        self.assertIn("[Service]\nExecStart=\nExecStart=/opt/pai/world/current/pai-world --bus-root /run/pai-bus\n", drop_in)
        self.assertIn("\nBindReadOnlyPaths=%s/opt:/opt/pai\nBindPaths=-/opt/pai/apps:/opt/pai/apps\n" % arm.SHOWN, drop_in)
        self.assertNotIn("/skills", drop_in)

    def test_who_reads_the_skills_is_shown_them_and_a_unit_that_names_them_too(self):
        """7's pai-speak plays a skill's recordings, by a word in its unit alone."""
        self.f.unit("pai-hear", "# /var/lib/pai/skills in a comment\n" + UNIT % ("h", "hear", "pai-hear"))
        self.f.unit("pai-mind", (UNIT % ("m", "mind", "pai-mind")).replace("--bus-root", "--recordings /var/lib/pai/skills --bus-root"))
        text = self.f.make()
        self.assertIn('READERS="pai-mind pai-tasks pai-hermes-gateway"', text)
        for name, shown in (("mind", True), ("tasks", True), ("hear", False)):
            self.assertEqual("/skills:/var/lib/pai/skills\n" in self.f.carried("units/pai-%s.service.d/zz-b-arm.conf" % name), shown, name)
        self.assertIn("/skills:/var/lib/pai/skills\n", self.f.carried("gateways/pai-hermes-gateway.service.d/zz-b-arm.conf"))

    def test_the_updaters_own_units_stay_the_lamps_with_what_starts_them(self):
        text = self.f.make()
        self.assertIn("#   lamp-update: it runs the lamp's own updater\n", text)
        with tarfile.open(os.path.join(self.f.artifact, "carried.tar")) as tar:
            self.assertEqual([n for n in tar.getnames() if "lamp-update" in n], [])

    def test_the_body_goes_only_when_it_is_asked_for(self):
        """With its helpers, or not at all. The reason stands in the script (the PM's 17:45, #12992)."""
        text = self.f.make()
        self.assertIn("#   pai-body: it moves the arm", text)
        self.assertNotRegex(text, r"[0-9a-f]{64}  pai-body")
        text = self.f.make(take=("pai-body",))
        self.assertNotIn("#   pai-body", text)
        self.assertIn(" body:pai-body,pai-body-measure ", text)
        self.assertRegex(text, r"[0-9a-f]{64}  pai-body-measure\n")

    def test_an_exception_is_written_down_with_its_reason(self):
        text = self.f.make(leave={"pai-act": "its test is red"})
        self.assertIn("#   pai-act: its test is red\n", text)
        self.assertIn("#   pai-act-run: its test is red\n", text)  # it starts the same program
        self.assertNotIn("act:pai-act", text)
        with self.assertRaises(SystemExit):
            arm.main([self.f.artifact, "--leave", "pai-act"])
        out = os.path.join(self.f.dir, "made")
        self.assertEqual(arm.main([self.f.artifact, "--root", self.f.root, "--leave", "pai-act=its test is red", "--take", "pai-body", "--out", out]), 0)
        with open(out) as f:
            self.assertEqual(f.read(), self.f.make(take=("pai-body",), leave={"pai-act": "its test is red"}))

    def test_the_archive_is_the_same_bytes_each_time(self):
        first = self.f.make()
        path = os.path.join(self.f.artifact, "carried.tar")
        before = arm.sha256(path)
        self.assertIn("%s  carried.tar\n" % before, first)
        with tarfile.open(path) as tar:
            files = sorted(e.name for e in tar if e.isfile())
            self.assertEqual({(e.uid, e.gid, e.mode) for e in tar if e.isfile()}, {(0, 0, 0o644)})
        self.assertEqual([n for n in files if n.startswith("s")],
                         ["sdk-python/pai/__init__.py", "skills/faq/moves/nod.json", "skills/faq/scripts/agent.py", "skills/faq/skill.toml"])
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

    def test_a_program_of_a_unit_the_artifact_does_not_list(self):
        self.f.unit("pai-gate")
        self.refused("pai-gate is not in the artifact's SHA256SUMS")

    def test_a_listed_binary_that_is_absent(self):
        for name in ("pai-bus", "pai-turn-end"):
            os.remove(os.path.join(self.f.artifact, name))
            self.refused("%s is not in the artifact" % name)
            self.f.programs(*PROGRAMS)

    def test_a_carried_file_the_repo_lacks(self):
        os.remove(os.path.join(self.f.root, "skills", "faq", "skill.toml"))
        with self.assertRaises(OSError):
            self.f.make()

    def test_lists_that_name_nothing(self):
        self.f.write(arm.SDK_LIST, "pub const FILES: &[(&str, &[u8])] = &[];")
        self.refused("name no file")
        self.f.write(arm.INSTALL, RUST.replace("RETIRED", "GONE"))
        self.refused("no list RETIRED")

    def test_a_unit_that_starts_nothing_of_the_builds(self):
        self.f.unit("pai-mind", "[Service]\nExecStart=/usr/bin/pai-mind\n")
        self.refused("doesn't start a program of the build")

    def test_a_start_line_over_two_lines(self):
        self.f.unit("pai-mind", "[Service]\nExecStart=/opt/pai/mind/current/pai-mind \\\n  --more\n")
        self.refused("more than one line")

    def test_a_model_outside_the_parts(self):
        self.f.write(os.path.join(arm.PRODUCT, "models.json"), '{"models":[{"path":"/opt/pai/hear/../../x","sha256":"0"}]}')
        self.refused("outside /opt/pai")

    def test_a_unit_the_build_says_is_retired(self):
        self.f.unit("pai-policy", UNIT % ("p", "world", "pai-world"))
        self.refused("pai-policy and says it is retired")

    def test_a_name_that_is_none_of_the_builds(self):
        self.refused("no unit pai-other", leave={"pai-other": "why"})
        self.refused("not one to ask for", take=("pai-mind",))


# A stand-in for systemd, as far as the script asks of it: A's units in etc/, B's in run/, which wins; a mask; drop-ins
# of both in name order; a start that does nothing on an unmet condition; and each program found where its unit shows it.
SYSTEMCTL = r"""#!/usr/bin/env python3
import fnmatch, os, shutil, subprocess, sys
lamp = os.environ["LAMP"]
etc, run, up = (os.path.join(lamp, d) for d in ("etc", "run", "up"))
bad = []  # the starts refused, as at the start limit
args = [a for a in sys.argv[1:] if a not in ("--value", "--no-block")]
verb, rest = args[0], args[1:]
def short(name):
    return name[:-len(".service")] if name.endswith(".service") else name
def text(name):
    unit = name if name.rsplit(".", 1)[-1] in ("socket", "timer", "path", "target") else name + ".service"
    paths = [p for p in (os.path.join(d, unit) for d in (run, etc)) if os.path.lexists(p)]
    if not paths or os.path.realpath(paths[0]) == "/dev/null":
        return None
    drops = {f: os.path.join(d, unit + ".d", f) for d in (etc, run)
             if os.path.isdir(os.path.join(d, unit + ".d")) for f in os.listdir(os.path.join(d, unit + ".d"))}
    return "\n".join(open(p).read() for p in paths[:1] + [drops[f] for f in sorted(drops)])
def flag(name):
    return os.path.join(up, name)
def binds(unit):
    return [b.lstrip("-").split(":") for l in unit.splitlines() if l.startswith(("BindPaths=", "BindReadOnlyPaths="))
            for b in l.split("=", 1)[1].split()]
def stop(name):
    shutil.rmtree(os.path.join(lamp, "proc", name), ignore_errors=True)
    if os.path.exists(flag(name)):
        os.remove(flag(name))
def start(name):
    unit = text(name)
    if unit is None:
        bad.append(name)
        return
    if os.path.exists(os.path.join(lamp, "refuse-" + name)):
        bad.append(name)
        return
    # Its first start fails; systemd's own next one, after the looks at it that the file names, does not.
    if os.path.exists(os.path.join(lamp, "late-" + name)):
        os.rename(os.path.join(lamp, "late-" + name), os.path.join(lamp, "again-" + name))
        bad.append(name)
        return
    if held(unit) or os.path.exists(os.path.join(lamp, "idle-" + name)):
        return
    if not any(l.startswith("ExecStart=/") for l in unit.splitlines()):
        open(flag(name), "w").write("on")
        return
    # What the unit sees at each path a line of its shows it another folder at, as its /proc/PID/root has it.
    line = [l for l in unit.splitlines() if l.startswith("ExecStart=/")][-1].split("=", 1)[1].split()[0]
    program = line.replace("/opt/pai/", os.path.join(lamp, "opt") + "/", 1)
    for source, seen in binds(unit):
        if source == "/opt/pai/apps":
            continue
        if not os.path.isdir(source):
            sys.exit("no %s to show" % source)
        if line.startswith(seen + "/"):
            program = source + line[len(seen):]
        if seen != "/opt/pai":
            at = os.path.join(lamp, "proc", name, "root") + seen
            os.makedirs(os.path.dirname(at), exist_ok=True)
            os.symlink(source, at)
    if not os.path.isfile(program):
        sys.exit("no %s to run" % program)
    os.makedirs(os.path.join(lamp, "proc", name), exist_ok=True)
    os.symlink(os.path.realpath(program), os.path.join(lamp, "proc", name, "exe"))
    open(flag(name), "w").write(os.path.relpath(program, lamp))
    # A's program can't read what B's wrote: it keeps that whole beside, and begins empty.
    kept = os.path.join(lamp, "stores", name, "store.db")
    if os.path.relpath(program, lamp).startswith("opt/") and os.path.exists(kept) and "newer" in open(kept).read():
        os.rename(kept, kept + ".newer-5-1766700000")
        for beside in ("set-aside/people-person-0a1b.json", "forgets-pending.unreadable-1766700000"):  # as the eyes do
            os.makedirs(os.path.dirname(os.path.join(os.path.dirname(kept), beside)), exist_ok=True)
            open(os.path.join(os.path.dirname(kept), beside), "w").close()
def held(unit):
    for l in unit.splitlines():
        if l.startswith("ConditionPathExists=") and not os.path.exists(l.split("=", 1)[1]):
            return "condition"
        # An ExecCondition that exits 1 to 254 skips the start, as systemd does.
        if l.startswith("ExecCondition=") and subprocess.run(l.split("=", 1)[1].lstrip("-@:+!|"), shell=True).returncode not in (0, 255):
            return "exec-condition"
    return ""
def named(pattern):
    if "*" not in pattern:
        return [short(pattern)]
    return [n for n in sorted(os.listdir(up)) if fnmatch.fnmatch(n, short(pattern))]
names = [n for r in rest for n in named(r)] if verb != "show" else [short(rest[-1])]
if verb in ("reset-failed", "restart", "start") and "pai-body" in names and os.path.exists(os.path.join(lamp, "home")):
    open(os.path.join(lamp, "forced-body"), "w").close()
if verb == "try-restart" and "pai-body" in names and os.path.exists(os.path.join(lamp, "drop-before-try")):
    stop("pai-body")
if verb == "cat":
    unit = text(names[0])
    sys.exit(1) if unit is None else print(unit)
elif verb == "try-restart":
    if os.path.exists(os.path.join(lamp, "refuse-try")):
        sys.exit(1)
    for name in names:
        if os.path.exists(flag(name)):
            stop(name)
            start(name)
    sys.exit(1 if bad else 0)
elif verb in ("stop", "start", "restart"):
    for name in names:
        if verb != "start":
            stop(name)
    for name in names:
        if verb != "stop":
            start(name)
    sys.exit(1 if bad else 0)
elif verb == "daemon-reload" and os.path.exists(os.path.join(lamp, "a-reload-starts-the-target")):
    for name in sorted(os.listdir(os.path.join(etc, "pai.target.wants"))):
        if text(short(name)) is not None and not os.path.exists(flag(short(name))):
            start(short(name))
elif verb == "is-failed":
    sys.exit(0 if os.path.exists(os.path.join(lamp, "refuse-" + names[0])) else 1)
elif verb == "is-active":
    name = names[0]
    if os.path.exists(os.path.join(lamp, "again-" + name)):
        again = os.path.join(lamp, "again-" + name)
        looks = open(again).read().split() or ["activating"]
        if looks[1:]:
            open(again, "w").write(" ".join(looks[1:]))
        else:
            os.remove(again)
            # All its tries fail: from now on it is refused, as one whose first start is.
            if os.path.exists(os.path.join(lamp, "failing-" + name)):
                os.rename(os.path.join(lamp, "failing-" + name), os.path.join(lamp, "refuse-" + name))
            start(name)
        print(looks[0])
        sys.exit(3)
    on = os.path.exists(flag(name))
    print("active" if on else "failed" if any(os.path.exists(os.path.join(lamp, w + name)) for w in ("refuse-", "failed-")) else "inactive")
    sys.exit(0 if on else 3)
elif verb == "show":
    name, on, unit = names[0], os.path.exists(flag(names[0])), text(names[0]) or ""
    print({"MainPID": name if on and os.path.exists(os.path.join(lamp, "proc", name)) else 0,  # the name serves as the pid
           "ActiveEnterTimestamp": "Tue 2026-12-22 20:00:00 +07" if on else "",
           "Type": "oneshot" if "Type=oneshot" in unit else "simple",
           "ConditionResult": "no" if held(unit) == "condition" else "yes",
           "Result": "exec-condition" if held(unit) == "exec-condition" else "success",
           "ExecMainStartTimestampMonotonic": 1 if os.path.exists(os.path.join(lamp, "idle-" + name)) else 0,
           }.get(rest[1], ""))
"""
STUBS = {
    "systemctl": SYSTEMCTL,
    "systemd-tmpfiles": '#!/bin/sh\ncat "$2" >> "$LAMP/tmpfiles"\nif [ -f "$LAMP/drop-at-place" ]; then systemctl stop pai-body; fi\n',
    "findmnt": "#!/bin/sh\necho rw,relatime\n",
    # The mind's journal as the lamp keeps it: what is left of it, in $LAMP/journal.
    "journalctl": '#!/bin/sh\ncat "$LAMP/journal" 2>/dev/null || true\n',
    "sha256sum": """#!/usr/bin/env python3
import hashlib, sys
def of(data): return hashlib.sha256(data).hexdigest()
if "-c" in sys.argv:
    for line in sys.stdin:
        said, name = line.split()
        assert of(open(name, "rb").read()) == said, name
elif sys.argv[1:]:
    for name in sys.argv[1:]: print(of(open(name, "rb").read()), "", name)
else:
    print(of(sys.stdin.buffer.read()), " -")
""",
}


class OnTheLamp(unittest.TestCase):
    """The script itself, run whole against the stand-in."""

    def setUp(self):
        self.f = Fixture()
        self.lamp = os.path.join(self.f.dir, "lamp")
        for d in ("etc", "run", "earlier", "up", "stubs", "mute"):
            os.makedirs(self.at(d))
        for name, body in STUBS.items():
            self.put("stubs/" + name, body)
            os.chmod(self.at("stubs/" + name), 0o755)
        self.shown = arm.SHOWN, arm.LAMPS_SKILLS, arm.LAMPS_SDK
        arm.SHOWN, arm.LAMPS_SKILLS, arm.LAMPS_SDK = self.at("shown"), self.at("skills"), self.at("sdk-python")
        # The lamp runs today's build: one program the new one has too, two it has no more, and its updater.
        for name in ("pai-world", "pai-voice", "pai-policy"):
            self.a_has(name)
        self.put("etc/lamp-update.service", "[Service]\nExecStart=/opt/pai/world/current/pai-world\n")
        # A's voice folder: its binary, and a model that is the hearing's now.
        self.put("opt/voice/current/turn.onnx", MODEL.decode())

    def a_has(self, name, start=True, text=None):
        part = name[len("pai-"):]
        self.put("etc/%s.service" % name, text or UNIT % (name, part, name))
        self.put("opt/%s/current/%s" % (part, name), "A's own " + name)
        os.makedirs(self.at("etc/pai.target.wants"), exist_ok=True)
        os.symlink("../%s.service" % name, self.at("etc/pai.target.wants/%s.service" % name))
        if start:
            self.systemctl("start", name)

    def at(self, name):
        return os.path.join(self.lamp, name)

    def put(self, path, text):
        os.makedirs(os.path.dirname(self.at(path)), exist_ok=True)
        with open(self.at(path), "w") as f:
            f.write(text)

    def read(self, path):
        with open(self.at(path)) as f:
            return f.read()

    def tearDown(self):
        arm.SHOWN, arm.LAMPS_SKILLS, arm.LAMPS_SDK = self.shown
        self.f.close()

    def env(self):
        return dict(os.environ, LAMP=self.lamp, PATH=self.at("stubs") + ":" + os.environ["PATH"])

    def systemctl(self, *args):
        return subprocess.run(["systemctl", *args], env=self.env(), check=False)

    def run_script(self, verb, extra=(), **sets):
        text = self.f.make(**sets)
        mute = " ".join(self.at("mute/" + n) for n in ("voice.json", "gate.json"))
        for name, value in (("SHOWN", self.at("shown")), ("RUNS", self.at("runs")), ("A", self.at("opt")),
                            ("ETC", self.at("etc")), ("U", self.at("run")), ("EARLIER", self.at("earlier")), ("MARK", self.at("mark")),
                            ("SKILLS", self.at("skills")), ("SDK", self.at("sdk-python")), ("KEPT", self.at("kept")),
                            ("PLACED", '"%s"' % self.at("state.json")), ("PROC", self.at("proc")), ("STORES", self.at("stores")), ("START_WAIT", "2"), ("BODY_WAIT", "2"),
                            ("MUTE", '"%s"' % mute)):
            lines = [l for l in text.split("\n") if l.startswith(name + "=")]
            self.assertEqual(len(lines), 1, name)
            text = text.replace("\n" + lines[0] + "\n", "\n%s=%s\n" % (name, value))
        path = os.path.join(self.f.dir, "barm-steps.sh")
        with open(path, "w") as f:
            f.write(text)
        args = list(extra) if extra else [self.f.artifact]
        return subprocess.run(["sh", path, verb, *args], env=self.env(), capture_output=True, text=True)

    def good(self, verb, **sets):
        done = self.run_script(verb, **sets)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return done

    def running(self):
        """What runs, and from where: a program of B's by its part and name alone."""
        found = {}
        for name in sorted(os.listdir(self.at("up"))):
            path = self.read("up/" + name).split("/")
            found[name] = "B " + path[-1] if path[:2] == ["shown", "opt"] else "/".join(path)
        return found

    BUILD = dict({n: "B " + p for n, p in RUNS.items()}, **{"pai-act-run.socket": "on"})

    def a_whole(self, before):
        self.assertEqual(self.running(), before)
        self.assertEqual(os.listdir(self.at("run")), [])
        for name in ("shown", "mark"):
            self.assertFalse(os.path.exists(self.at(name)), name)
        self.assertEqual(sorted(os.listdir(self.at("opt"))), sorted({"policy", "voice", "world"} | {
            n[len("pai-"):] for n in before if n.startswith("pai-")}))

    def test_on_puts_the_whole_build_on_and_back_returns_the_lamp(self):
        before, etc = self.running(), sorted(os.listdir(self.at("etc")))
        for _ in range(2):  # a second `on` too
            self.good("on")
            self.assertEqual(self.running(), self.BUILD)
            self.assertIn("B is on, all of the build", self.good("check").stdout)
        # The hearing's model is the lamp's own file, wherever A keeps it, and its helper is beside it.
        self.assertEqual(self.read("shown/opt/hear/current/turn.onnx"), MODEL.decode())
        self.assertEqual(self.read("shown/opt/hear/current/pai-turn-end"), "binary pai-turn-end")
        self.assertIn("/run/pai-pictures", self.read("tmpfiles"))
        self.good("back")
        self.a_whole(before)
        self.assertEqual(sorted(os.listdir(self.at("etc"))), etc)

    def test_arm_off_looks_before_every_on_and_a_held_arm_stays_off(self):
        self.a_has("pai-body")
        done = self.run_script("on", arm_off=True)
        self.assertEqual(done.returncode, 1)
        self.assertIn("not off. Nothing changed", done.stderr)
        self.systemctl("stop", "pai-body")
        done = self.run_script("on", arm_off=True)
        self.assertEqual(done.returncode, 1)
        self.assertIn("not held off", done.stderr)
        self.assertFalse(os.path.exists(self.at("mark")))
        self.put("etc/pai-body.service.d/zz-arm-off.conf", "[Unit]\nConditionPathExists=/etc/pai/arm-on\n")
        for verb in ("on", "on", "back"):
            self.good(verb, arm_off=True)
            self.systemctl("start", "pai-body")
            self.assertNotIn("pai-body", self.running(), verb)
        shutil.rmtree(self.at("run"))   # a reboot
        os.makedirs(self.at("run"))
        self.systemctl("start", "pai-body")
        self.assertNotIn("pai-body", self.running())

    def test_the_updater_and_what_isnt_asked_for_stay_the_lamps(self):
        self.a_has("pai-body")
        self.good("on")
        self.assertEqual(self.running()["pai-body"], "opt/body/current/pai-body")
        self.assertEqual([n for n in os.listdir(self.at("run")) if "body" in n or "lamp-" in n], [])
        self.good("back")
        self.good("on", take=("pai-body",))
        self.assertEqual(self.running()["pai-body"], "B pai-body")
        self.good("check", take=("pai-body",))
        self.good("back", take=("pai-body",))
        self.assertEqual(self.running()["pai-body"], "opt/body/current/pai-body")
        self.assertFalse(os.path.lexists(self.at("run/pai-body.service")))

    def test_home_refuses_a_stopped_or_failed_body_before_changing_units(self):
        self.a_has("pai-body", start=False)
        self.put("home", "")
        before = self.running()
        for state in ("inactive", "failed"):
            if state == "failed":
                self.put("failed-pai-body", "")
            with self.subTest(state=state):
                result = self.run_script("on", take=("pai-body",), home=True)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("pai-body.service", result.stderr)
                self.assertEqual(self.running(), before)
                self.assertFalse(os.path.exists(self.at("mark")))
                self.assertFalse(os.path.exists(self.at("forced-body")))
                self.assertEqual(os.listdir(self.at("run")), [])

    def test_home_only_restarts_a_running_motor_in_either_direction(self):
        self.a_has("pai-body")
        self.put("home", "")
        self.good("on", take=("pai-body",), home=True)
        self.assertEqual(self.running()["pai-body"], "B pai-body")
        self.good("back", take=("pai-body",), home=True)
        self.assertEqual(self.running()["pai-body"], "opt/body/current/pai-body")
        self.assertFalse(os.path.exists(self.at("forced-body")))

    def test_home_waits_for_trial_motor_at_back_and_installed_motor_on_retry(self):
        self.a_has("pai-body")
        self.put("home", "")
        self.good("on", take=("pai-body",), home=True)
        self.systemctl("stop", "pai-body")
        self.put("again-pai-body", "activating activating")
        self.good("back", take=("pai-body",), home=True)
        self.assertEqual(self.running()["pai-body"], "opt/body/current/pai-body")
        self.assertFalse(os.path.lexists(self.at("run/pai-body.service")))
        self.good("on", take=("pai-body",), home=True)
        self.put("late-pai-body", "deactivating activating")
        self.good("back", take=("pai-body",), home=True)
        self.assertEqual(self.running()["pai-body"], "opt/body/current/pai-body")
        self.assertFalse(os.path.exists(self.at("forced-body")))

    def test_home_back_keeps_trial_intact_when_motor_is_still_starting(self):
        self.a_has("pai-body")
        self.good("on", take=("pai-body",), home=True)
        self.systemctl("stop", "pai-body")
        self.put("again-pai-body", "activating " * 4)
        result = self.run_script("back", take=("pai-body",), home=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("activating", result.stderr)
        self.assertEqual(result.stderr.count("The arm is still starting, stay clear."), 1)
        self.assertIn("Keep clear", result.stderr)
        self.assertTrue(os.path.isfile(self.at("mark/found")))
        self.assertFalse(os.path.islink(self.at("run/pai-body.service")))
        self.good("back", take=("pai-body",), home=True)
        self.assertEqual(self.running()["pai-body"], "opt/body/current/pai-body")

    def test_home_refused_restart_is_not_proved_by_old_active_motor(self):
        self.a_has("pai-body")
        self.put("refuse-try", "")
        result = self.run_script("on", take=("pai-body",), home=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Could not confirm the arm restart", result.stderr)
        self.assertEqual(self.running()["pai-body"], "opt/body/current/pai-body")

    def test_home_motor_stopping_during_place_is_not_revived_by_reload(self):
        self.a_has("pai-body")
        self.put("home", "")
        self.put("a-reload-starts-the-target", "")
        self.put("drop-at-place", "")
        result = self.run_script("on", take=("pai-body",), home=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("stopped during the switch", result.stderr)
        self.assertNotIn("pai-body", self.running())
        self.good("back", take=("pai-body",), home=True)
        self.assertNotIn("pai-body", self.running())
        self.assertFalse(os.path.exists(self.at("forced-body")))

    def test_home_motor_stopping_at_the_restart_is_not_started(self):
        self.a_has("pai-body")
        self.put("home", "")
        self.put("drop-before-try", "")
        result = self.run_script("on", take=("pai-body",), home=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("pai-body.service is down", result.stderr)
        self.assertNotIn("pai-body", self.running())
        self.assertFalse(os.path.exists(self.at("forced-body")))

    def test_back_leaves_no_body_mask_when_only_the_trial_had_a_body(self):
        self.good("on", take=("pai-body",))
        self.good("back", take=("pai-body",))
        self.assertNotIn("pai-body", self.running())
        self.assertFalse(os.path.lexists(self.at("run/pai-body.service")))

    def test_back_does_not_restart_a_body_that_failed_during_the_trial(self):
        self.a_has("pai-body")
        self.good("on", take=("pai-body",))
        self.systemctl("stop", "pai-body")
        self.put("failed-pai-body", "")
        self.put("a-reload-starts-the-target", "")
        self.good("back", take=("pai-body",))
        self.assertNotIn("pai-body", self.running())
        self.assertEqual(os.readlink(self.at("run/pai-body.service")), "/dev/null")

    def test_a_body_that_was_off_stays_off_whatever_starts_the_lamps_target(self):
        """`main`'s body stands up by itself, and pai-setup-done.path starts the target at every reload (Pipeline, 26 Dec)."""
        self.a_has("pai-body", start=False)
        self.put("a-reload-starts-the-target", "")
        self.assertIn("pai-body: it was off, so it is held off", self.good("on").stdout)
        self.assertNotIn("pai-body", self.running())
        self.good("back")
        self.assertNotIn("pai-body", self.running())
        # Asked for it goes on, by the build's own unit, and off again with it.
        self.good("on", take=("pai-body",))
        self.assertEqual(self.running()["pai-body"], "B pai-body")
        self.good("back")
        self.assertNotIn("pai-body", self.running())
        self.assertEqual(os.listdir(self.at("run")), ["pai-body.service"])
        # As it said to have it again.
        os.remove(self.at("run/pai-body.service"))
        self.systemctl("daemon-reload")
        self.assertEqual(self.running()["pai-body"], "opt/body/current/pai-body")

    def test_a_body_that_let_go_after_a_fault_stays_down(self):
        """It is `failed` then, not `inactive`, and has to stay down most of all (Pipeline, 26 Dec 2026)."""
        self.a_has("pai-body", start=False)
        self.put("failed-pai-body", "")
        self.put("a-reload-starts-the-target", "")
        self.assertIn("pai-body: it was off, so it is held off", self.good("on").stdout)
        self.assertNotIn("pai-body", self.running())
        self.good("on", take=("pai-body",))
        self.assertEqual(self.running()["pai-body"], "B pai-body")
        self.good("back")
        self.assertNotIn("pai-body", self.running())

    def test_a_condition_on_a_file_of_the_builds_is_asked_of_that_file(self):
        """A new part starts only once its model is there, and the lamp's own disk doesn't have it (pai-same-voice)."""
        name = "/opt/pai/hear/current/turn.onnx"
        self.f.unit("pai-hear", (UNIT % ("h", "hear", "pai-hear")).replace(
            "[Service]", "ConditionPathExists=%s\nConditionPathIsDirectory=/opt/pai/apps\n[Service]" % name, 1))
        self.good("on")
        self.assertEqual(self.running()["pai-hear"], "B pai-hear")
        placed = self.read("run/pai-hear.service")
        self.assertIn("ConditionPathExists=%s/opt/hear/current/turn.onnx\n" % arm.SHOWN, placed)
        self.assertIn("ConditionPathIsDirectory=/opt/pai/apps\n", placed)
        self.assertIn("ExecStart=/opt/pai/hear/current/pai-hear", placed)

    def test_whatever_else_is_in_the_lamps_folder_is_still_there_for_bs_programs(self):
        """A part that stays the lamp's, a file of nobody's, and the Store apps, which each program is shown live."""
        self.a_has("pai-body")
        self.put("opt/release", "the lamp's")
        self.put("opt/apps/chess/run", "an app")
        self.good("on")
        self.assertEqual(self.read("shown/opt/body/current/pai-body"), "A's own pai-body")
        self.assertEqual(self.read("shown/opt/release"), "the lamp's")
        self.assertEqual(os.listdir(self.at("shown/opt/apps")), [])
        self.good("back")
        self.assertEqual(self.read("opt/apps/chess/run"), "an app")

    def test_a_setting_of_the_lamps_own_stays_and_its_start_line_doesnt_win(self):
        self.put("etc/pai-world.service.d/person.conf", "[Service]\nEnvironment=MINE=on\nExecStart=\nExecStart=/opt/pai/voice/current/pai-voice\n")
        self.good("on")
        self.assertEqual(self.running()["pai-world"], "B pai-world")
        self.assertIn("MINE=on", subprocess.run(["systemctl", "cat", "pai-world"], env=self.env(), capture_output=True, text=True).stdout)

    def test_what_the_owner_masked_or_turned_off_stays_so(self):
        self.a_has("pai-tasks", start=False)
        os.remove(self.at("etc/pai.target.wants/pai-tasks.service"))
        os.symlink("/dev/null", self.at("etc/pai-act.service"))
        on = self.good("on")
        self.assertIn("pai-act.service: masked by the lamp's owner", on.stdout)
        self.assertIn("pai-tasks.service: turned off on this lamp", on.stdout)
        self.assertEqual({n for n in self.BUILD if n not in self.running()}, {"pai-act", "pai-tasks"})
        self.good("check")
        self.systemctl("start", "pai-tasks")  # by hand, or by another program: it is the build's
        self.assertEqual(self.running()["pai-tasks"], "B pai-tasks")

    def test_what_only_a_boot_starts_is_the_builds_but_isnt_started(self):
        self.good("on")
        self.assertTrue(os.path.exists(self.at("run/pai-setup-recover.service")))
        self.assertNotIn("pai-setup-recover", self.running())
        self.systemctl("start", "pai-setup-recover")
        self.good("on")
        self.assertEqual(self.running()["pai-setup-recover"], "B pai-setup")

    def test_a_socket_that_is_the_lamps_to_the_letter_is_left_alone(self):
        shutil.copy(os.path.join(self.f.root, arm.PRODUCT, "pai-act-run.socket"), self.at("etc"))
        self.good("on")
        self.assertFalse(os.path.exists(self.at("run/pai-act-run.socket")))
        self.assertTrue(os.path.exists(self.at("run/pai-act-run@.service")))

    def test_a_model_the_lamp_hasnt_changes_nothing_and_may_come_with_the_build(self):
        os.remove(self.at("opt/voice/current/turn.onnx"))
        self.put("opt/voice/turn.onnx", "another model of that name")
        before = self.running()
        done = self.run_script("on")
        self.assertEqual(done.returncode, 1)
        self.assertIn("the lamp has no hear/current/turn.onnx", done.stderr)
        self.assertEqual(self.running(), before)
        self.assertEqual(os.listdir(self.at("run")), [])
        self.assertFalse(os.path.exists(self.at("shown.new")))
        os.makedirs(os.path.join(self.f.artifact, "files"))
        with open(os.path.join(self.f.artifact, "files", "turn.onnx"), "wb") as f:
            f.write(MODEL)
        self.good("on")

    def test_a_b_of_an_earlier_script_is_taken_off_by_its_own(self):
        self.put("earlier/pai-world.service.d/zz-b-arm.conf", "[Service]\n")
        before = self.running()
        done = self.run_script("on")
        self.assertEqual(done.returncode, 1)
        self.assertIn("run its own back first", done.stderr)
        self.assertEqual(self.running(), before)

    def test_another_builds_b_over_this_one_leaves_nothing_of_it(self):
        self.f.unit("pai-other")
        self.good("on")
        self.assertIn("pai-other", self.running())
        self.f.drop("pai-other.service")
        self.good("on")
        self.assertEqual(self.running(), self.BUILD)
        self.assertFalse(os.path.exists(self.at("run/pai-other.service")))
        self.good("back")

    def test_what_a_b_before_stopped_and_this_one_leaves_alone_runs_again(self):
        self.good("on")
        self.assertNotIn("pai-policy", self.running())
        self.f.write(arm.INSTALL, RUST.replace('"pai-policy.service"', '"pai-peek.service"'))
        self.good("on")
        self.assertEqual(self.running()["pai-policy"], "opt/policy/current/pai-policy")

    def test_a_second_on_puts_new_files_beside_the_running_ones(self):
        """A program that runs can't be written in place ("Text file busy", Pipeline's 08:57 on #12464)."""
        self.good("on")
        old = os.stat(self.at("shown/opt/mind/current/pai-mind")).st_ino
        self.f.programs(*PROGRAMS, more=", newer")
        self.good("on")
        self.assertEqual(self.read("shown/opt/mind/current/pai-mind"), "binary pai-mind, newer")
        self.assertNotEqual(os.stat(self.at("shown/opt/mind/current/pai-mind")).st_ino, old)
        self.assertFalse(os.path.exists(self.at("shown.old")))
        self.good("check")

    def test_the_builds_skills_and_sdk_are_shown_in_place_of_the_lamps_and_go_with_b(self):
        """The programs that read the two folders see the build's while B is on. The lamp's own folders keep
        every byte: its updater looks after them, and undid files put there by hand (25 Dec 2026)."""
        def tree(name):
            return {p: self.read(p) for p in (os.path.relpath(os.path.join(d, n), self.lamp)
                                              for d, _, names in os.walk(self.at(name)) for n in names)}
        self.put("skills/faq/skill.toml", "the lamp's old faq")
        self.put("skills/faq/old.toml", "gone from the build's")
        self.put("skills/dance/skill.toml", "the product's once")
        self.put("skills/wind-down/skill.toml", "the product's once, placed in its old folder")
        self.put("skills/good-morning/skill.toml", "made by a person")
        self.put("skills/store-key.pub", "a key")
        self.put("sdk-python/lampos/__init__.py", "the lamp's old SDK")
        self.put("state.json", '{"settings":{"%s/faq/skill.toml":"1","%s/dance/skill.toml":"2",'
                 '"/var/lib/lampOS/skills/wind-down/skill.toml":"3"}}' % ((self.at("skills"),) * 2))
        before = {n: tree(n) for n in ("skills", "sdk-python")}
        self.a_has("pai-hermes-gateway")
        started = self.running()
        self.assertIn("left out, no longer the product's: dance wind-down", self.good("on").stdout)
        seen = "proc/pai-hermes-gateway/root" + self.at("skills")
        self.assertEqual(self.read("shown/opt/hermes-gateway/current/pai-hermes-gateway"), "A's own pai-hermes-gateway")
        self.assertEqual(sorted(os.listdir(self.at(seen))), ["faq", "good-morning", "store-key.pub"])
        self.assertEqual(sorted(os.listdir(self.at(seen + "/faq"))), ["moves", "scripts", "skill.toml"])
        self.assertEqual(self.read(seen + "/faq/skill.toml"), "the build's faq")
        self.assertIn("pai-hermes-gateway: has the build's skills and SDK", self.good("check").stdout)
        self.assertEqual({n: tree(n) for n in before}, before)
        # One started without its lines sees the lamp's folder, and check says so.
        shutil.rmtree(self.at("proc/pai-tasks/root"))
        check = self.run_script("check")
        self.assertEqual(check.returncode, 1)
        self.assertIn("pai-tasks doesn't have the build's skills and SDK", check.stderr)
        # A skill made while B is on is the person's: it stays when B goes, and through a second `on`.
        self.put("shown/skills/tea-time/skill.toml", "made while B was on")
        self.good("on")
        self.assertIn("tea-time", os.listdir(self.at("shown/skills")))
        self.put("shown/skills/tea-two/skill.toml", "made after it")
        self.good("back")
        after = tree("skills")
        self.assertEqual(after.pop("skills/tea-time/skill.toml"), "made while B was on")
        self.assertEqual(after.pop("skills/tea-two/skill.toml"), "made after it")
        self.assertEqual({"skills": after, "sdk-python": tree("sdk-python")}, before)
        self.a_whole(started)

    def test_what_a_person_changed_or_removed_while_b_was_on_is_so_on_the_lamp_after(self):
        """Their own skills only. Nothing of theirs is deleted: what can't have its name is put beside, and said."""
        put, read = self.put, self.read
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

    def test_with_no_record_of_the_updaters_every_skill_the_build_lacks_is_kept(self):
        os.makedirs(self.at("skills/dance"))
        on = self.run_script("on")
        self.assertEqual(on.returncode, 0, on.stdout + on.stderr)
        self.assertIn("no record of the skills the updater placed", on.stderr)
        self.assertEqual(sorted(os.listdir(self.at("shown/skills"))), ["dance", "faq"])

    def test_a_carried_archive_that_is_not_the_builds_changes_nothing(self):
        self.assertNotEqual(self.run_script("on", extra=(self.f.dir,)).returncode, 0)
        self.assertEqual(os.listdir(self.at("run")), [])

    def test_previous_puts_the_b_before_this_one_back_in_one_step(self):
        """With no B before, `previous` changes nothing (the PM's 05:58)."""
        alone = self.run_script("previous")
        self.assertEqual(alone.returncode, 1)
        self.assertIn("no previous B to go back to", alone.stderr)
        self.good("on")
        first = os.path.join(self.f.dir, "first")
        shutil.copytree(self.f.artifact, first)
        self.put("runs/current/dir", first)  # each build has a folder of its own
        self.f.unit("pai-other")
        self.good("on")
        self.assertIn("pai-other", self.running())
        back = self.run_script("previous")
        self.assertEqual(back.returncode, 0, back.stdout + back.stderr)
        self.assertIn("the previous B is on", back.stdout)
        self.assertEqual(self.running(), self.BUILD)

    def test_a_program_that_comes_up_at_its_second_start_doesnt_stop_the_build_halfway(self):
        """25 Dec 2026: the body gave up at its first read, and the build's own programs stayed the old ones."""
        self.put("late-pai-world", "")
        self.assertIn("pai-world.service came up at a later try, after 1 s", self.good("on").stdout)
        self.assertEqual(self.running(), self.BUILD)
        self.good("check")

    def test_a_program_whose_next_try_is_still_to_come_is_waited_for(self):
        """26 Dec 2026, the rehearsal of build 7-q: a look fell on the 0.15 s in which a failed body ends, and `on` said it came up."""
        self.put("late-pai-world", "activating deactivating")
        self.assertIn("pai-world.service came up at a later try, after 2 s", self.good("on").stdout)
        self.assertEqual(self.running(), self.BUILD)

    def test_a_program_that_is_down_after_its_tries_isnt_said_to_have_come_up(self):
        self.put("late-pai-mind", "activating deactivating")
        self.put("failing-pai-mind", "")
        done = self.run_script("on")
        self.assertEqual(done.returncode, 1)
        self.assertIn("pai-mind.service failed to start", done.stderr)
        self.assertNotIn("came up", done.stdout)

    def test_a_program_that_stays_down_is_named_and_the_rest_is_the_builds(self):
        self.put("refuse-pai-mind", "")
        done = self.run_script("on")
        self.assertEqual(done.returncode, 1)
        self.assertIn("pai-mind.service failed to start", done.stderr)
        self.assertNotIn("B is on: ", done.stdout)
        self.assertEqual(self.running(), {n: p for n, p in self.BUILD.items() if n != "pai-mind"})
        self.assertIn("B is not fully on: pai-mind.service is failed", self.run_script("check").stderr)

    def test_what_was_down_before_b_is_said_and_is_no_fault_of_bs(self):
        self.systemctl("stop", "pai-world")
        self.put("refuse-pai-world", "")
        before = self.running()
        self.assertIn("pai-world.service is failed, as it was before B", self.good("on").stdout)
        self.assertIn("as it was before B", self.good("check").stdout)
        self.assertIn("pai-world.service is down, as it was before B", self.good("back").stdout)
        self.a_whole(before)

    def test_check_takes_a_unit_its_own_condition_holds_off(self):
        """pai-bridge's unit has an ExecCondition (Connect SDK on), so with it off systemd skips its start and it stays
        inactive: that is a good B, and check says so (blue's HOLD on #12533). One that is just not there still fails."""
        self.put("condition", "#!/bin/sh\nexit 1\n")
        os.chmod(self.at("condition"), 0o755)
        self.f.unit("pai-world", (UNIT % ("w", "world", "pai-world")).replace("[Service]\n", "[Service]\nExecCondition=%s\n" % self.at("condition")))
        self.good("on")
        self.assertNotIn("pai-world", self.running())
        self.assertRegex(self.good("check").stdout, r"pai-world.service +inactive not due on this lamp\n")
        self.put("condition", "#!/bin/sh\nexit 0\n")
        self.assertIn("B is not fully on: pai-world.service is inactive, not active\n", self.run_script("check").stderr)

    def test_check_takes_one_that_ended_well_by_itself(self):
        self.put("idle-pai-world", "")  # as pai-play does with nothing to listen to
        self.good("on")
        self.assertRegex(self.good("check").stdout, r"pai-world.service +inactive ended well by itself\n")

    def test_check_says_why_it_fails(self):
        self.assertIn("there is no B", self.run_script("check").stderr)
        self.good("on")
        self.put("up/pai-policy", "opt/policy/current/pai-policy")
        self.systemctl("stop", "pai-world")
        os.remove(self.at("proc/pai-mind/exe"))
        os.symlink(self.at("opt/world/current/pai-world"), self.at("proc/pai-mind/exe"))
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 1)
        for why in ("pai-world.service is inactive, not active", "pai-policy is active, though the build no longer has it",
                    "pai-mind.service doesn't run the build's pai-mind"):
            self.assertIn("B is not fully on: %s\n" % why, checked.stderr)

    def test_what_the_build_no_longer_has_stays_down_when_something_starts_it(self):
        self.good("on")
        self.systemctl("restart", "pai-policy")
        self.assertNotIn("pai-policy", self.running())

    def test_back_fails_and_names_what_the_lamps_programs_could_not_read(self):
        """An alarm of a kind the older pai-schedule doesn't know: it sets every alarm aside (Reviewer 4, 26 Dec 2026)."""
        self.put("stores/pai-world/store.db.newer-2-1", "from an update long ago")
        self.put("stores/pai-policy/store.db", "any build's")
        self.put("stores/pai-world/store.db", "any build's")
        self.good("on")
        self.assertEqual(self.good("back").stderr, "")
        self.good("on")
        self.put("stores/pai-world/store.db", "a newer build's")
        self.put("a-reload-starts-the-target", "")  # so A's program is up before `back` starts it
        done = self.run_script("back")
        self.assertEqual(done.returncode, 1)
        self.assertIn("can't read what B wrote here", done.stderr)
        self.assertIn(self.at("stores/pai-world/store.db.newer-5-1766700000") + "\n", done.stderr)
        self.assertNotIn("store.db.newer-2-1\n", done.stderr)
        self.assertIn("/set-aside/people-person-0a1b.json\n", done.stderr)
        self.assertIn("/forgets-pending.unreadable-1766700000\n", done.stderr)
        self.assertNotIn("A is back", done.stdout)
        self.assertEqual(os.listdir(self.at("run")), [])

    def test_back_fails_and_names_a_program_that_does_not_start_again(self):
        for name in ("pai-policy", "pai-world"):  # one stopped, one of the build's
            self.good("on")
            self.put("refuse-" + name, "")
            done = self.run_script("back")
            self.assertEqual(done.returncode, 1)
            self.assertIn("did not start: %s.service\n" % name, done.stderr)
            self.assertNotIn("A is back", done.stdout)
            # The rest of A is back all the same, and nothing of B is left.
            self.assertEqual(self.running()["pai-voice"], "opt/voice/current/pai-voice")
            self.assertEqual(os.listdir(self.at("run")), [])
            self.assertFalse(os.path.exists(self.at("shown")))
            os.remove(self.at("refuse-" + name))
            self.systemctl("start", name)

    def journal(self, *lines):
        self.put("journal", "".join(line + "\n" for line in lines))

    def test_check_reads_the_streams_model_and_newest_step(self):
        self.good("on")
        self.journal("pai-thought: its model answers (HTTP 200)",
                     "pai-thought: step s-41: a change (hearing/line); 2 actions, 610 ms",
                     "pai-thought: step s-42: the clock; 0 actions, 580 ms")
        said = self.good("check").stdout
        self.assertIn("pai-thought: its model answers (HTTP 200)\n", said)
        self.assertIn("pai-thought: step s-42: the clock; 0 actions, 580 ms\n", said)
        self.journal("pai-thought: its model answers (HTTP 200)")
        self.assertIn("pai-thought: no step in the journal yet\n", self.good("check").stdout)
        self.journal("pai-thought: its model can't be reached: HTTP 503")
        self.assertIn("B is not fully on: the stream can't reach its model\n", self.run_script("check").stderr)
        self.systemctl("stop", "pai-thought")
        self.assertIn("B is not fully on: pai-thought is not running; its last word: "
                      "pai-thought: its model can't be reached: HTTP 503\n", self.run_script("check").stderr)

    def test_check_fails_when_the_mind_cannot_reach_its_model(self):
        self.good("on")
        self.journal("pai-mind: its model answers (HTTP 200)", "pai-mind: its model can't be reached: HTTP 503")
        checked = self.run_script("check")
        self.assertEqual(checked.returncode, 1)
        self.assertIn("pai-mind: its model can't be reached: HTTP 503\n", checked.stdout)
        self.assertIn("B is not fully on: the mind can't reach its model\n", checked.stderr)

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
        self.put("mute/" + name, text)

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

class TheRepo(unittest.TestCase):
    """This build, as the switch reads it."""

    def setUp(self):
        self.texts, self.kept = arm.units(arm.ROOT, [], {})
        self.of, self.parts = arm.programs(self.texts)
        self.install = arm.read(arm.ROOT, arm.INSTALL).decode()

    def test_every_unit_of_the_build_goes_or_has_its_reason(self):
        folder = os.path.join(arm.ROOT, arm.PRODUCT)
        every = {n for n in os.listdir(folder) if n.rsplit(".", 1)[-1] in ("service", "socket", "timer", "path", "target", "slice")}
        self.assertEqual(every, set(self.texts) | {n for n in every if arm.stem(n) in self.kept})
        self.assertIn("lamp-update", self.kept)
        self.assertEqual([n for n in self.kept if n.startswith("pai-") and "updater" not in self.kept[n]], list(arm.ASKED))
        self.assertEqual([n for n in arm.retired(self.install) if n + ".service" in every], [])
        self.assertIn("pai-voice", arm.retired(self.install))

    def test_a_program_that_starts_another_finds_it_beside_it(self):
        self.assertIn("pai-turn-end", arm.beside(self.install)["pai-hear"])
        files = arm.carried_files(arm.ROOT, self.texts, self.of, self.parts)
        self.assertIn(b" hear/current/smart-turn-", files["models"])
        self.assertNotIn(b" body/", files["models"])
        self.assertIn(b"pai-mind.service mind pai-mind\n", files["programs"])

    def test_who_reads_the_skills_is_a_unit_of_the_builds(self):
        stems = {n[:-len(".service")] for n in self.texts if n.endswith(".service")}
        self.assertEqual([n for n in arm.READERS if n not in stems and n not in arm.GATEWAYS], [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
