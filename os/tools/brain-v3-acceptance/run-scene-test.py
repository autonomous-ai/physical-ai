#!/usr/bin/env python3
"""The scene runner's own tests: python3 -B -I os/tools/brain-v3-acceptance/run-scene-test.py

The programs are stand-ins (shell scripts in a temporary folder), so nothing is built and no lamp runs: what
is tested is the runner's own steps, in order, and what it never forgets."""

import contextlib
import importlib.util
import io
import json
import os
import re
import socket
import stat
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, file))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


runner = load("run_scene", "run-scene.py")
checker = load("check", "check.py")

SIM = """#!/bin/sh
# The lamp's stand-in: scene-clock makes the file, run says it is a sim-paths build and stays, scene ends.
case "$1" in
scene-clock) echo "$*" > "$2/clock-args"; echo "1 2" > "$2/scene-clock"; exit 0 ;;
run) echo "$*" > "$2/run-args"; env > "$2/run-env"
     # A program of its own beside it, and the bus: what a cut has to end, and to put away.
     [ -n "$STUB_PARTS" ] && { mkdir -p "$2/bus"; sleep 600 & echo "$!" >> "$2/parts"; }
     [ -n "$STUB_SIM_EXITS" ] && { echo "cannot listen on 127.0.0.1:7731: Address already in use" >&2; exit 1; }
     [ -n "$STUB_NO_LINE" ] || echo "pai-bus: built for the virtual lamp (sim-paths): a stand-in"
     exec sleep 600 ;;
scene) echo "$*" > "$3/scene-args"; echo "played" ; exit "${STUB_SCENE_RC:-0}" ;;
esac
exit 3
"""
BUS = """#!/bin/sh
# The recorder's stand-in: writes its file (the last argument) and stays.
for last; do :; done
echo '{"recording": {"format": 1}}' > "$last"
exec sleep 600
"""
CHECK = """#!/bin/sh
echo "PASS one-clock: stand-in"
echo "PASS no-words: stand-in"
[ -n "$STUB_CHECK_FAILS" ] && { echo "FAIL asleep: stand-in"; exit 1; }
echo "WARN recording-gaps: stand-in"
exit 0
"""


def slurp(path):
    with open(path) as handle:
        return handle.read()


def script(path, text):
    with open(path, "w") as out:
        out.write(text)
    os.chmod(path, os.stat(path).st_mode | stat.S_IXUSR)


class Bench(unittest.TestCase):
    def setUp(self):
        # dir="/tmp": tempfile's own default root is long on a Mac (/var/folders/.../T/), long enough on
        # its own to make the 39-byte folder cap (LONGEST_FOLDER) fail every test here, not just a real
        # socket's.
        self.temp = tempfile.TemporaryDirectory(dir="/tmp")
        self.addCleanup(self.temp.cleanup)
        self.bin = os.path.join(self.temp.name, "bin")
        os.mkdir(self.bin)
        script(os.path.join(self.bin, "pai-sim"), SIM)
        script(os.path.join(self.bin, "pai-bus"), BUS)
        self.check = os.path.join(self.temp.name, "check")
        script(self.check, CHECK)
        self.root = os.path.join(self.temp.name, "r")
        self.saved = dict(os.environ)
        self.addCleanup(self.restore)

    def restore(self):
        os.environ.clear()
        os.environ.update(self.saved)

    def go(self, scene, *more, **environment):
        os.environ.update({key: value for key, value in environment.items()})
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = runner.main([scene, "--no-build", "--bin", self.bin, "--root", self.root, "--settle", "0.3",
                                "--recorder-wait", "0.3", "--settle-after", "0", "--check-with", self.check,
                                *more])
        return code, out.getvalue()

    def folders(self):
        return sorted(os.listdir(self.root)) if os.path.isdir(self.root) else []

    def only_folder(self):
        names = self.folders()
        self.assertEqual(len(names), 1, names)
        return os.path.join(self.root, names[0])


class Table(unittest.TestCase):
    def test_every_scene_the_checker_knows_has_a_row_and_nothing_else(self):
        self.assertEqual(set(runner.SCENES), set(checker.SCENES))

    def test_every_scene_file_and_model_exists(self):
        for name, spec in runner.SCENES.items():
            self.assertTrue(spec.get("made") or os.path.isfile(os.path.join(runner.SCENE_FILES, spec["file"])), name)
            for part in spec["run"]:
                if part.endswith(".json"):
                    self.assertTrue(os.path.isfile(part), (name, part))

    def test_every_scripted_stream_answers_inside_the_lamps_wait(self):
        # pai-mind's FIRST_WITHIN: a first word later than 8 s is `stalled`, no step. thought-cancel waits it out on purpose.
        for name, spec in runner.SCENES.items():
            for part in spec["run"]:
                if part.endswith(".thought.json") and name != "thought-cancel":
                    with open(part, encoding="utf-8") as script:
                        for turn in json.load(script)["turns"]:
                            self.assertLess(turn.get("first_ms", 0), 8000, name)

    def test_no_scene_plays_past_ten_times_and_the_timed_ones_at_one(self):
        for name, spec in runner.SCENES.items():
            self.assertTrue(0 < spec["speed"] <= 10, name)
        for name in ("line", "posture", "reminder", "reminder-stalled", "reminder-asked", "task"):
            self.assertEqual(runner.SCENES[name]["speed"], 1, name)

    def test_matched_stops_have_only_the_prompt_in_the_scene(self):
        from array import array
        from pathlib import Path
        made = load("made", "made-scene.py")
        voices = {}
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for seed in range(1, 41):
                made.make("spoken-stop", str(seed), folder)
                case, = json.loads((root / "cases.json").read_text())["cases"]
                lines = (root / "made.scene").read_text().splitlines()[1:]
                mode, word = case["mode"], case["word"]
                self.assertEqual(sum(" say " in line for line in lines), 1)
                self.assertNotIn("stop", " ".join(lines).lower())
                self.assertEqual(case["request"]["speaker"], word["speaker"])
                self.assertEqual(word["speaker"] % 8, 7)
                voices.setdefault(mode, set()).add(word["speaker"])
                pcm = array("h", (root / "stop.pcm").read_bytes())
                self.assertEqual(len(pcm), word["samples"])
                if not case["act"]:
                    self.assertLess(case["delay_us"] + len(pcm) * 1e6 / 16000, 2e6)
                if mode == "short":
                    reference = pcm
                else:
                    self.assertEqual(pcm, reference)
                if mode == "story":
                    self.assertEqual(case["act"], "act.scanning")
                    self.assertIn("[scanning]", (root / "made.model.json").read_text())
        self.assertEqual({mode: len(v) for mode, v in voices.items()},
                         dict(short=10, dance=10, light=10, story=10))

    def test_misheard_and_waiting(self):
        from pathlib import Path
        made = load("made", "made-scene.py")
        for seed in range(41, 61):
            with tempfile.TemporaryDirectory() as folder:
                made.make("spoken-stop", str(seed), folder)
                root = Path(folder)
                case, = json.loads((root / "cases.json").read_text())["cases"]
                self.assertEqual(case["word"]["text"], "Stop.")
                if seed % 2:
                    self.assertEqual(case["mode"], "misheard")
                    self.assertIn(case["transcript"], ("So.", "Solve."))
                    self.assertEqual(case["act"], "act.light_show")
                    self.assertFalse((root / "made.thought.json").exists())
                else:
                    self.assertEqual(case["mode"], "waiting")
                    self.assertIn("so funny", (root / "made.thought.json").read_text())
                    self.assertEqual(case["delay_us"] - 20_000, 200_000)

    def test_only_the_sleep_scenes_are_made_at_night(self):
        # The sleep scenes (PM 08:09, one rule, no clock) play the same rule at 14:00 and at 23:00 on purpose.
        hours = {"sleep-night": "23:00", "sleep-afternoon": "14:00", "sleep-wakes": "14:00",
                 "sleep-muted": "14:00", "alone-awake": "14:00"}
        for name, spec in runner.SCENES.items():
            self.assertEqual(spec["at"], hours.get(name, "10:00"), name)

    def test_every_scene_plays_at_an_hour_that_has_come(self):
        # Between midnight and 10:00, today's 10:00 is ahead of real time, and seven topics went missing from every recording
        # (the 08:00 build's run, 24 Dec 00:17 UTC).
        with open(os.path.join(HERE, "run-scene.py"), encoding="utf-8") as source:
            text = source.read()
        self.assertIn('"--at-last", spec["at"]', text)
        self.assertNotIn('"--at",', text)

    def test_the_build_always_carries_the_sim_paths_features(self):
        build, skills = runner.build_commands("/x/target/release")
        self.assertEqual(build[build.index("--features") + 1], "pai-bus/sim-paths,pai-sim/sim-paths")
        self.assertIn("--locked", build)
        for program in ("pai-sim", "pai-mind", "pai-schedule", "pai-update"):
            self.assertIn(program, build)
        self.assertEqual(skills[1], "product-skills")
        self.assertTrue(skills[-1].endswith("builtin-skills"))

    def test_the_build_names_every_program_a_run_can_start(self):
        # The source names what `--full`/`--kit` can start (`kit_parts.rs`'s own `_PROGRAM` constants), not
        # a list copied here to go stale: read it, rather than guess at it again.
        kit_parts = slurp(os.path.join(runner.OS, "crates", "sim", "src", "kit_parts.rs"))
        started = set(re.findall(r'_PROGRAM: &str = "(pai-[a-z-]+)"', kit_parts))
        self.assertIn("pai-act", started)  # the source stays the ground truth; this just says it was read
        started |= {"pai-sim", "pai-bus", "pai-body", "pai-control", "pai-skills", "lamp-bridge",
                    "pai-actions", "pai-update"}
        build, _ = runner.build_commands("/x/target/release")
        for program in sorted(started):
            self.assertIn(program, build, program)

    def test_ports_are_found_free_and_differ(self):
        for _ in range(5):
            first, second = runner.free_ports(2)
            self.assertNotEqual(first, second)
            for port in (first, second):
                with socket.socket() as sock:
                    sock.bind(("127.0.0.1", port))

    def test_the_run_takes_the_ports_it_was_given(self):
        args = runner.run_command("company-answered", "/d", 1111, 2222)
        self.assertEqual(args[:2], ["run", "/d"])
        self.assertIn("--kit=1111", args)
        self.assertEqual(args[args.index("--listen") + 1], "127.0.0.1:2222")
        self.assertNotIn("--kit", args)
        line = runner.run_command("line", "/d", 1111, 2222)
        self.assertEqual(line.count("--brain"), 1)
        self.assertFalse([part for part in line if part.startswith("--kit")])

    def test_a_loaded_computer_is_said_and_a_quiet_one_is_not(self):
        self.assertIsNone(runner.load_note([3.0, 5.0], 64))
        self.assertIn("load average 29.3 on 64 cores", runner.load_note([2.0, 29.3], 64))
        self.assertIsNone(runner.load_note([15.9], 64))
        self.assertIsNotNone(runner.load_note([16.1], 64))

    def test_the_count_reads_a_report(self):
        self.assertEqual(runner.count("PASS a: x\nPASS b: y\nFAIL c: z\nWARN d: w\nPASSED\n"), (2, 1, 1))


class Runs(Bench):
    def test_a_passing_scene_exits_0_and_says_its_counts_and_the_recording(self):
        code, out = self.go("company-answered")
        self.assertEqual(code, 0, out)
        folder = self.only_folder()
        self.assertIn("company-answered: 2 PASS, 0 FAIL, 1 WARN", out)
        self.assertIn(f"recording: {os.path.join(folder, 'rec.jsonl')}", out)
        self.assertTrue(os.path.isfile(os.path.join(folder, "rec.jsonl")))

    def test_it_uses_the_scenes_own_clock_speed_and_the_found_ports(self):
        code, out = self.go("company-answered")
        self.assertEqual(code, 0, out)
        folder = self.only_folder()
        self.assertEqual(slurp(os.path.join(folder, "clock-args")).split(),
                         ["scene-clock", folder, "--at-last", "10:00"])
        run = slurp(os.path.join(folder, "run-args")).split()
        self.assertEqual(run[:2], ["run", folder])
        self.assertTrue(any(part.startswith("--kit=") and part[6:].isdigit() for part in run), run)
        self.assertIn("--full", run)
        self.assertIn("--brain", run)
        scene = slurp(os.path.join(folder, "scene-args")).split()
        self.assertEqual(scene[-2:], ["--speed", "10"])
        self.assertTrue(scene[1].endswith("company-answered.scene"), scene)

    def test_a_failed_check_exits_1_and_says_which(self):
        code, out = self.go("company-answered", STUB_CHECK_FAILS="1")
        self.assertEqual(code, 1, out)
        self.assertIn("FAIL asleep: stand-in", out)
        self.assertIn("company-answered: 2 PASS, 1 FAIL, 0 WARN", out)

    def test_a_scene_that_does_not_play_exits_2(self):
        code, out = self.go("company-answered", STUB_SCENE_RC="1")
        self.assertEqual(code, 2, out)
        self.assertIn("the scene did not play", out)

    def test_a_lamp_that_ends_at_once_exits_2_with_its_words(self):
        code, out = self.go("company-answered", STUB_SIM_EXITS="1")
        self.assertEqual(code, 2, out)
        self.assertIn("Address already in use", out)

    def test_a_build_without_sim_paths_exits_2(self):
        code, out = self.go("company-answered", STUB_NO_LINE="1")
        self.assertEqual(code, 2, out)
        self.assertIn("not a sim-paths build", out)

    def test_the_lamp_gets_no_xdg_runtime_dir(self):
        code, out = self.go("line", XDG_RUNTIME_DIR="/run/user/1000")
        self.assertEqual(code, 0, out)
        env = slurp(os.path.join(self.only_folder(), "run-env"))
        self.assertNotIn("XDG_RUNTIME_DIR", env)
        self.assertIn(self.bin, [line for line in env.splitlines() if line.startswith("PATH=")][0])

    def test_every_pid_it_started_is_recorded_and_ended(self):
        for expected in (0, 1):
            code, out = self.go("company-answered", **({"STUB_CHECK_FAILS": "1"} if expected else {}))
            self.assertEqual(code, expected, out)
        for name in self.folders():
            lines = slurp(os.path.join(self.root, name, "pids")).split("\n")
            pids = [line.split() for line in lines if line]
            self.assertEqual(sorted(pid[0] for pid in pids), ["lamp", "recorder"])
            for _, pid in pids:
                with self.assertRaises(ProcessLookupError):
                    os.kill(int(pid), 0)

    def test_a_scene_with_its_power_cut_plays_the_one_before_and_ends_every_program_of_that_lamp(self):
        code, said = self.go("power-gone", STUB_PARTS="1")
        self.assertEqual(code, 0, said)
        folder = self.only_folder()
        first = int(slurp(os.path.join(folder, "parts")).split()[0])
        self.addCleanup(lambda: [os.kill(int(pid), 9) for pid in slurp(os.path.join(folder, "parts")).split()[1:]])
        self.assertRaises(ProcessLookupError, os.kill, first, 0)
        self.assertTrue(os.path.isdir(os.path.join(folder, "bus-before")) and os.path.isdir(os.path.join(folder, "bus")))
        self.assertIn("power-gone.scene", slurp(os.path.join(folder, "scene-args")))
        names = [line.split()[0] for line in slurp(os.path.join(folder, "pids")).splitlines()]
        self.assertEqual(names, ["lamp-before", "lamp", "recorder"])

    def test_a_made_scene_is_made_from_its_number_and_played_with_its_own_script(self):
        code, said = self.go("made-timers", "--seed", "7")
        self.assertEqual(code, 0, said)
        folder = self.only_folder()
        self.assertIn("number 7", slurp(os.path.join(folder, "made.scene")))
        self.assertIn("made.scene", slurp(os.path.join(folder, "scene-args")))
        self.assertIn("--mind-script", slurp(os.path.join(folder, "run-args")))
        self.assertIn("made.model.json", slurp(os.path.join(folder, "run-args")))
        self.assertEqual(len(json.loads(slurp(os.path.join(folder, "cases.json")))["cases"]), 8)

    def test_pids_end_when_the_lamp_fails_too(self):
        code, _ = self.go("company-answered", STUB_SCENE_RC="1")
        self.assertEqual(code, 2)
        for line in slurp(os.path.join(self.only_folder(), "pids")).split("\n"):
            if line:
                with self.assertRaises(ProcessLookupError):
                    os.kill(int(line.split()[1]), 0)

    def test_the_folder_name_is_short_and_says_its_scene(self):
        self.go("company-answered")
        folder = self.only_folder()
        self.assertLess(len(os.path.basename(folder)), 16)
        self.assertEqual(slurp(os.path.join(folder, "scene")).strip(), "company-answered")
        # 8x5090's own default (home 12 bytes + /.lampsim) leaves the lamp's longest socket under 103 bytes.
        longest = len("/home/system/.lampsim/") + len(os.path.basename(folder))
        self.assertLessEqual(longest + len("/bus/humans/faces/tracked/subs/attention.4194304.99.sock"), 103)

    def test_each_run_has_its_own_private_folder(self):
        self.go("company-answered")
        self.go("company-answered")
        names = self.folders()
        self.assertEqual(len(names), 2, names)
        for name in names:
            self.assertEqual(stat.S_IMODE(os.stat(os.path.join(self.root, name)).st_mode), 0o700)
        self.assertEqual(stat.S_IMODE(os.stat(self.root).st_mode), 0o700)

    def test_a_scene_past_ten_times_is_refused_before_anything_starts(self):
        code, out = self.go("company-answered", "--speed", "30")
        self.assertEqual(code, 2, out)
        self.assertEqual(self.folders(), [])

    def test_a_long_root_is_refused_for_the_socket(self):
        os.environ["HOME"] = self.temp.name
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = runner.main(["company-answered", "--no-build", "--bin", self.bin, "--root",
                                os.path.join(self.temp.name, "a" * 80)])
        self.assertEqual(code, 2)
        self.assertIn("too long", out.getvalue())


class Counts(unittest.TestCase):
    """count-plays.py, on folders as the plays leave them."""

    def test_a_play_that_died_is_told_and_not_counted(self):
        with tempfile.TemporaryDirectory() as folder:
            for name, log in (("a", "CASE ok tea: told\nCASE bad soup: never set\nFAIL made-timers"), ("b", "CASE ok tea: told\nPASS made-timers"), ("c", None)):
                os.makedirs(os.path.join(folder, name))
                with open(os.path.join(folder, name, "check.log" if log else "sim.log"), "w") as out:
                    out.write(log or "it died")
            count = lambda planned: subprocess.run([sys.executable, "-I", os.path.join(os.path.dirname(os.path.abspath(__file__)), "count-plays.py"), folder,
                                                    "--planned", str(planned)], capture_output=True, text=True).stdout
            self.assertIn("made-timers: 2 of 3 right, in 2 play(s)", count(3))
            self.assertIn("NO RESULT: 1 of 3 play(s)", count(3))
            self.assertNotIn("NO RESULT", count(2))
            self.assertNotIn("PLANNED", count(2))
            self.assertIn("MORE PLAYS THAN PLANNED: 2, not 1", count(1))


class Gone(unittest.TestCase):
    """gone-play.py: what counts as cut in the middle of something."""

    def test_only_what_was_going_on_was_cut_in_its_middle(self):
        gone, s = load("gone_play", "gone-play.py"), 1_000_000
        dances = lambda at, what="dance_529": (at * s, "act/now", {"head": {"now": {"what": what}, "waiting": []}})
        story = lambda begun, ended, end="whole": {"at_us": begun * s, "ended_us": ended * s, "end": end, "answer": gone.STORY[:80]}
        for state, asked, messages, shown in (
                ("rest", [], [], True),
                ("dance", [], [dances(99)], True),
                ("dance", [], [dances(98), dances(99, None)], False),   # over just before
                ("dance", [], [dances(90)], False),                      # too old to be known
                ("dance", [], [dances(101)], False),                     # begun after it went
                ("dance", [], [], False),
                ("talk", [story(97, 104)], [], True),
                ("talk", [story(97, 100, "broken")], [], True),
                ("talk", [story(80, 88)], [(99 * s, "voice/state", {"state": "speaking"})], True),
                ("talk", [story(80, 88)], [(99 * s, "voice/state", {"state": "resting"})], False),
                ("talk", [story(65, 70, "broken")], [(99 * s, "voice/state", {"state": "resting"})], False),   # it broke off by itself, long before
                ("into", [], [(99 * s, "voice/state", {"state": "speaking"})], False),   # it said something, and no story
        ):
            with self.subTest(state=state, asked=asked, messages=messages):
                missing = gone.going_on(state, 100 * s, asked, messages)
                self.assertEqual(missing is None, shown, missing)
                self.assertTrue(shown or missing.endswith("nothing shown"))


if __name__ == "__main__":
    unittest.main()
