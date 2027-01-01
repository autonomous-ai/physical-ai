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
import runpy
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
against = load("against_branch", "against-branch.py")

SIM = """#!/bin/sh
# The lamp's stand-in: scene-clock makes the file, run says it is a sim-paths build and stays, scene ends.
case "$1" in
scene-clock) echo "$*" > "$2/clock-args"; echo "1 2" > "$2/scene-clock"; exit 0 ;;
run) echo "$*" > "$2/run-args"; env > "$2/run-env"
     # A program of its own beside it, in a group of its own as `pai-sim` starts each, and the bus: what a cut has to end, and to put away.
     [ -n "$STUB_PARTS" ] && { mkdir -p "$2/bus"; python3 -c 'import os; os.setpgid(0, 0); os.execvp("sleep", ["sleep", "600"])' & echo "$!" >> "$2/parts"; }
     [ -n "$STUB_SIM_EXITS" ] && { echo "cannot listen on 127.0.0.1:7731: Address already in use" >&2; exit 1; }
     [ -n "$STUB_NO_LINE" ] || echo "pai-bus: built for the virtual lamp (sim-paths): a stand-in"
     exec sleep 600 ;;
scene) echo "$*" > "$3/scene-args"; echo "played" ; exit "${STUB_SCENE_RC:-0}" ;;
esac
exit 3
"""
BUS = """#!/bin/sh
# The recorder's stand-in: writes its file (the last argument) and stays. Asked what it dropped, it says so.
for last; do :; done
[ "$last" = drops ] && { [ -n "$STUB_NO_DROPS" ] && { echo "no bus here" >&2; exit 1; }; echo "hearing/turn world.7.28 dropped=2"; exit 0; }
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
        # its own to make the folder cap (LONGEST_FOLDER) fail every test here, not just a real
        # socket's.
        self.temp = tempfile.TemporaryDirectory(dir="/tmp")
        self.addCleanup(self.temp.cleanup)
        self.bin = os.path.join(self.temp.name, "bin")
        os.mkdir(self.bin)
        script(os.path.join(self.bin, "pai-sim"), SIM)
        script(os.path.join(self.bin, "pai-bus"), BUS)
        self.check = os.path.join(self.temp.name, "check")
        script(self.check, CHECK)
        short = tempfile.TemporaryDirectory(dir="/tmp", prefix="")
        self.addCleanup(short.cleanup)
        self.root = short.name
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
    def test_a_scene_that_no_run_plays_says_why(self):
        # 27 lay there, on 28 Dec, and five of them had been red for days with nobody to see it. Each is named whole: a new one of the
        # same family has to be played, or named here too.
        why = {
            "played as the programs are built": ("thought-step",),
            "more than an hour long": ("come-back",),
            "they want `thought/state`, and since the thinking alone puts it to rest no program says that":
                ("sleep-afternoon", "sleep-night", "sleep-wakes"),
            "they want `voice/stt` and who heard a line, and no program says either":
                ("split-hey", "split-reply", "split-unnamed", "split-room", "split-long", "split-two", "split-stop",
                 "split-conversation"),
            "drawn by a number, for a count of many plays: each was played once on 28 Dec":
                ("made-timers", "made-stories", "made-arrivals", "made-returns", "made-timers-steps", "made-reminders", "made-mutes",
                 "made-asleep", "made-timers-whole", "made-timers-prompt", "made-timers-pairs", "made-timers-restarted", "made-forgets", "made-forgets-more",
                 "made-forgets-restarted", "made-forgets-nothing", "made-gate", "made-settings", "made-settings-more", "made-wishes",
                 "made-new-lamp", "made-world-gap", "made-one-gone", "made-room", "made-room-night", "made-airs", "made-skill-lines",
                 "made-touches", "made-slide", "made-company", "made-stops", "made-beside", "made-promises"),
            "the update waits for the product owner's word": ("made-updates",),
            "its film is on no branch, a hand gives its folder": ("made-film",),
        }
        with open(against.WORKFLOW) as text:
            played = {scene.split()[0] for scene in against.asked_for(text.read())}
        self.assertEqual(sorted(scene for scene in runner.SCENES if scene not in played), sorted(name for names in why.values() for name in names))

    def test_every_check_has_its_scene(self):
        # `scene_skill_point_light` stood in the checker, on 28 Dec, and no scene of that name could be played.
        checks = {name.removeprefix("scene_").replace("_", "-") for name in vars(checker) if name.startswith("scene_")}
        self.assertGreater(len(checks), 100)
        waiting = {*checker.WAITING, "sleep-quiet"}  # The last one is part of another's.
        no_scenes = {"at", "end"}
        self.assertEqual(sorted((checks | set(checker.SCENES)) - set(runner.SCENES) - waiting - no_scenes), [])

    def test_no_scene_turns_a_part_red_by_itself(self):
        # Whether a change broke it is the last job's to say, beside the branch's own run.
        with open(os.path.join(HERE, "..", "..", "..", ".github", "workflows", "lampos-brain-v3-scenes.yml"), encoding="utf-8") as workflow:
            steps = re.split(r"\n      - ", workflow.read())
        played = [step for step in steps if re.search(r"run-scene\.py \S+ .*--no-build", step)]
        self.assertGreater(len(played), 100)
        self.assertEqual([step.split("\n")[0] for step in played if "continue-on-error: true" not in step], [])

    def test_a_change_to_any_program_of_the_scenes_plays_them(self):
        # `pai-act` was in none of the two lists, and a change to it alone played nothing.
        with open(os.path.join(HERE, "..", "..", "..", ".github", "workflows", "lampos-brain-v3-scenes.yml"), encoding="utf-8") as workflow:
            lists = re.findall(r"\n    paths:\n((?:      - .*\n)+)", workflow.read())
        self.assertEqual(len(lists), 2)
        self.assertEqual(*lists)
        # A scene builds these too, and what it holds the lamp to isn't theirs.
        beside = {"lamp-bridge", "pai-control", "pai-controls", "pai-setup", "pai-update"}
        for package in set(runner.PACKAGES) | {"pai-act", "pai-speak", "pai-thought"}:
            if package not in beside:
                self.assertIn(f"'os/crates/{package.removeprefix('pai-')}/**'", lists[0])
        for crate in re.findall(r"'(os/crates/[a-z-]+)/\*\*'", lists[0]):
            there = subprocess.run(["git", "-C", HERE, "cat-file", "-e", f"HEAD:{crate}"], capture_output=True).returncode
            self.assertEqual(there, 0, crate)

    def test_every_scene_the_checker_knows_has_a_row_and_nothing_else(self):
        self.assertEqual(set(runner.SCENES), set(checker.SCENES))

    def test_a_scene_whose_check_reads_the_streams_asks_is_given_them(self):
        # `sleep-wakes` wasn't, and its check that each wake starts a fresh conversation left itself out without a word.
        with open(os.path.join(HERE, "check.py"), encoding="utf-8") as source:
            made = {part.split("(")[0]: part for part in re.split(r"^def ", source.read(), flags=re.M)[1:]}
        reads = [name for name in runner.SCENES if any(call in made.get("scene_" + name.replace("-", "_"), "")
                 for call in ("args.thought_requests", "told_once_it_happened("))]
        self.assertGreater(len(reads), 20)
        self.assertEqual([name for name in reads if name not in runner.STREAM_SCENES], [])

    def test_every_scene_file_and_model_exists(self):
        for name, spec in runner.SCENES.items():
            self.assertTrue(spec.get("made") or os.path.isfile(os.path.join(runner.SCENE_FILES, spec["file"])), name)
            for part in spec["run"]:
                if part.endswith(".json"):
                    self.assertTrue(os.path.isfile(part), (name, part))

    def test_no_script_says_a_field_twice(self):
        """The stand-in for the model refuses such a script, and the lamp ends at once; Python takes the last and says nothing."""
        def once(fields):
            names = [name for name, _ in fields]
            self.assertEqual(len(names), len(set(names)), names)
            return dict(fields)
        for name in sorted(os.listdir(runner.SCENE_FILES)):
            if name.endswith(".json"):
                with self.subTest(name):
                    json.loads(slurp(os.path.join(runner.SCENE_FILES, name)), object_pairs_hook=once)

    def test_every_scripted_talk_answers_whatever_it_is_asked(self):
        """A question no turn fits is refused (500), and the lamp then rightly goes past that model for the next ones too (contract 0.422): the small
        questions' script answered a person with "person" (27 Dec 2026)."""
        narrows = {"when", "first", "role", "holds", "ends", "each", "status", "whole"}
        def answers(turns):
            return any(turn.get("again") and not narrows & set(turn) for turn in turns)
        for name in sorted(os.listdir(runner.SCENE_FILES)):
            if name.endswith(".model.json"):
                with self.subTest(name):
                    self.assertTrue(answers(json.loads(slurp(os.path.join(runner.SCENE_FILES, name)))["turns"]))
        made = runpy.run_path(runner.MADE)
        for kind in made["KINDS"]:
            with self.subTest(kind), tempfile.TemporaryDirectory() as folder:
                number = "1"
                if kind == "film":  # Its number is the film's folder.
                    number = os.path.join(folder, "a-film")
                    os.makedirs(number)
                    load("film", "film.py").put(number, "a", 5.0, [], [{"film": "a", "at": 0.0, "by": "look", "text": "seen: a desk"}])
                made["make"](kind, number, folder)
                self.assertTrue(answers(json.loads(slurp(os.path.join(folder, "made.model.json")))["turns"]))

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
        for name in ("line", "posture", "reminder", "reminder-stalled", "reminder-asked", "asked-at-a-pause", "need-as-it-rings", "need-and-a-call", "task"):
            self.assertEqual(runner.SCENES[name]["speed"], 1, name)

    def test_only_the_sleep_scenes_are_made_at_night(self):
        # The sleep scenes (PM 08:09, one rule, no clock) play the same rule at 14:00 and at 23:00 on purpose.
        hours = {"made-room-night": "02:10", "sleep-night": "23:00", "sleep-afternoon": "14:00", "sleep-wakes": "14:00",
                 "sleep-muted": "14:00", "alone-awake": "14:00", "night-rest": "23:00",
                 # On the computer's own day: the memory's pages go by that.
                 "memory-put-right": "00:05"}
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
                    "pai-update"}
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
        args = runner.run_command("reminder", "/d", 1111, 2222)
        self.assertEqual(args[:2], ["run", "/d"])
        self.assertIn("--kit=1111", args)
        self.assertEqual(args[args.index("--listen") + 1], "127.0.0.1:2222")
        self.assertNotIn("--kit", args)
        speaks = runner.run_command("line", "/d", 1111, 2222, lamp_speaks=True)
        self.assertIn("--lamp-speaks", speaks)
        line = runner.run_command("line", "/d", 1111, 2222)
        self.assertNotIn("--lamp-speaks", line)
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
        code, out = self.go("reminder")
        self.assertEqual(code, 0, out)
        folder = self.only_folder()
        self.assertIn("reminder: 2 PASS, 0 FAIL, 1 WARN", out)
        self.assertIn(f"recording: {os.path.join(folder, 'rec.jsonl')}", out)
        self.assertTrue(os.path.isfile(os.path.join(folder, "rec.jsonl")))

    def test_it_uses_the_scenes_own_clock_speed_and_the_found_ports(self):
        code, out = self.go("reminder")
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
        self.assertEqual(scene[-2:], ["--speed", "1"])
        self.assertTrue(scene[1].endswith("reminder.scene"), scene)

    def test_what_the_bus_dropped_is_asked_while_the_lamp_runs_and_given_to_the_check(self):
        self.go("line")
        kept = os.path.join(self.only_folder(), "drops.txt")
        self.assertEqual(slurp(kept), "hearing/turn world.7.28 dropped=2\n")
        script(self.check, '#!/bin/sh\necho "PASS args: $*"\n')
        code, _ = self.go("line")
        logs = [slurp(os.path.join(self.root, name, "check.log")) for name in self.folders()]
        self.assertEqual((code, sum("--drops" in log for log in logs)), (0, 1))

    def test_a_bus_that_doesnt_say_what_it_dropped_is_no_play(self):
        code, _ = self.go("line", STUB_NO_DROPS="1")
        self.assertEqual(code, 2)

    def test_a_failed_check_exits_1_and_says_which(self):
        code, out = self.go("reminder", STUB_CHECK_FAILS="1")
        self.assertEqual(code, 1, out)
        self.assertIn("FAIL asleep: stand-in", out)
        self.assertIn("reminder: 2 PASS, 1 FAIL, 0 WARN", out)

    def test_its_result_is_kept_for_the_comparison_when_a_file_is_named(self):
        with tempfile.TemporaryDirectory() as folder:
            os.environ["BRAIN_V3_RESULTS"] = os.path.join(folder, "results")
            try:
                self.go("reminder", STUB_CHECK_FAILS="1")
            finally:
                path = os.environ.pop("BRAIN_V3_RESULTS")
            kept = against.results([path])
        self.assertEqual([(one["code"], one["failed"]) for one in kept.values()], [(1, ["asleep"])])

    def test_a_scene_that_does_not_play_exits_2(self):
        code, out = self.go("reminder", STUB_SCENE_RC="1")
        self.assertEqual(code, 2, out)
        self.assertIn("the scene did not play", out)

    def test_a_lamp_that_ends_at_once_exits_2_with_its_words(self):
        code, out = self.go("reminder", STUB_SIM_EXITS="1")
        self.assertEqual(code, 2, out)
        self.assertIn("Address already in use", out)

    def test_a_build_without_sim_paths_exits_2(self):
        code, out = self.go("reminder", STUB_NO_LINE="1")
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
            code, out = self.go("reminder", **({"STUB_CHECK_FAILS": "1"} if expected else {}))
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

    def test_the_scenes_know_how_a_job_is_told(self):
        """A script or a check that waits for words the talk is no longer asked with passes over a job nobody told."""
        here = os.path.dirname(os.path.abspath(__file__))
        os_folder = os.path.join(here, "..", "..")
        asks = re.search(r'const WORK_ASK: &str = "([^"]*)"', slurp(os.path.join(os_folder, "crates/mind/src/owed.rs"))).group(1)
        had = re.search(r'const HAD_RESULT: &str = "([^"]*)"', slurp(os.path.join(os_folder, "crates/mind/src/owed.rs"))).group(1)
        had = re.sub(r"\\\n\s*", "", had)
        waits = re.search(r'^TELLS_WORK = "([^"]*)"', slurp(os.path.join(here, "check.py")), re.M).group(1)
        self.assertIn(waits, asks.lower())
        for name in ("task", "task-fails", "task-long", "task-long-talk", "task-long-cut", "task-long-company", "task-plan", "task-two", "task-write", "slide-job"):
            turns = json.loads(slurp(os.path.join(os_folder, "crates/sim/scenes", name + ".model.json")))["turns"]
            self.assertIn(waits, [turn.get("when") for turn in turns], name)
            # And whether they have had it: with no answer the lamp tells it a second time, in plain words.
            knows = [turn["first"] for turn in turns if turn.get("say") == "yes" and turn.get("again") and turn.get("first")]
            self.assertTrue(knows and all(words in had for words in knows), name)

    def test_a_made_scene_is_made_from_its_number_and_played_with_its_own_script(self):
        code, said = self.go("made-timers", "--seed", "7")
        self.assertEqual(code, 0, said)
        folder = self.only_folder()
        self.assertIn("number 7", slurp(os.path.join(folder, "made.scene")))
        self.assertIn("made.scene", slurp(os.path.join(folder, "scene-args")))
        self.assertIn("--mind-script", slurp(os.path.join(folder, "run-args")))
        self.assertIn("made.model.json", slurp(os.path.join(folder, "run-args")))
        self.assertEqual(len(json.loads(slurp(os.path.join(folder, "cases.json")))["cases"]), 8)

    def test_the_first_hearing_cannot_spend_a_made_skills_only_pick(self):
        code, said = self.go("made-skills", "--seed", "1")
        self.assertEqual(code, 0, said)
        folder = self.only_folder()
        turns = json.loads(slurp(os.path.join(folder, "made.thought.json")))["turns"]
        cases = json.loads(slurp(os.path.join(folder, "cases.json")))["cases"]
        self.assertEqual(len(cases), 5)
        # The program's own words for a line that was for another person: they changed, and the scene waited for the old ones.
        stream = slurp(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "thought", "src", "stream.rs"))
        told, = re.findall(r'SaidTo::Person => "([^"]+)"', stream)
        for case in cases:
            # Two of one skill's kinds may come in one play, each for its own words.
            pick, = [t for t in turns if t.get("say", "").startswith(case["skill"] + ":") and t["say"].endswith(case["words"])]
            self.assertFalse(pick.get("again"))
            words = json.dumps(case["words"])
            self.assertNotIn(pick["when"], "they said: " + words)
            self.assertNotIn(pick["when"], "they said to you: " + words)
            self.assertIn(pick["when"], f"{told}: " + words)

    def test_pids_end_when_the_lamp_fails_too(self):
        code, _ = self.go("reminder", STUB_SCENE_RC="1")
        self.assertEqual(code, 2)
        for line in slurp(os.path.join(self.only_folder(), "pids")).split("\n"):
            if line:
                with self.assertRaises(ProcessLookupError):
                    os.kill(int(line.split()[1]), 0)

    def test_the_folder_name_is_short_and_says_its_scene(self):
        self.go("reminder")
        folder = self.only_folder()
        self.assertLess(len(os.path.basename(folder)), 16)
        self.assertEqual(slurp(os.path.join(folder, "scene")).strip(), "reminder")
        # In CI's own home, and 8x5090's, the default root leaves the lamp's longest socket room.
        for home in ("/home/runner", "/home/system"):
            self.assertLessEqual(len(f"{home}/.p/{os.path.basename(folder)}"), runner.LONGEST_FOLDER)

    def test_each_run_has_its_own_private_folder(self):
        self.go("reminder")
        self.go("reminder")
        names = self.folders()
        self.assertEqual(len(names), 2, names)
        for name in names:
            self.assertEqual(stat.S_IMODE(os.stat(os.path.join(self.root, name)).st_mode), 0o700)
        self.assertEqual(stat.S_IMODE(os.stat(self.root).st_mode), 0o700)

    def test_a_scene_past_ten_times_is_refused_before_anything_starts(self):
        code, out = self.go("reminder", "--speed", "30")
        self.assertEqual(code, 2, out)
        self.assertEqual(self.folders(), [])

    def test_a_long_root_is_refused_for_the_socket(self):
        os.environ["HOME"] = self.temp.name
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = runner.main(["reminder", "--no-build", "--bin", self.bin, "--root",
                                os.path.join(self.temp.name, "a" * 80)])
        self.assertEqual(code, 2)
        self.assertIn("too long", out.getvalue())


class AgainstTheBranch(unittest.TestCase):
    """against-branch.py: red for what is green on the branch and not here, and for a new red one that nobody has put their name to."""

    ok, red, unplayed = {"code": 0, "failed": []}, {"code": 1, "failed": ["asleep"]}, {"code": 2, "failed": []}

    def told(self, here, branch, again=None):
        scenes = ["one", "made --seed 1", "made --seed 2"]
        with tempfile.TemporaryDirectory() as folder:
            def kept(name, found):
                path = os.path.join(folder, name)
                with open(path, "w") as out:
                    out.writelines(json.dumps({"scene": scene, **result}) + "\n" for scene, result in found.items())
                return path
            workflow, mends, out = (os.path.join(folder, name) for name in ("w.yml", "mends.json", "out"))
            with open(workflow, "w") as text:
                text.writelines(f"        if: matrix.part == {n} && (success() || failure())\n        run: python3 -B -I os/tools/brain-v3-acceptance/"
                                f'run-scene.py {scene} --root "$HOME/.p" --no-build\n' for n, scene in enumerate(scenes))
            with open(mends, "w") as text:
                json.dump({"one": {"who": "Quiet", "why": "it sleeps"}}, text)
            played = []

            def play(suspects, minutes, root):
                played.extend(suspects)
                left = [scene for scene in suspects if (again or {}).get(scene) == "no time"]
                return {scene: (again or {}).get(scene, self.red) for scene in suspects if scene not in left}, left
            was, against.play_again = against.play_again, play
            try:
                with contextlib.redirect_stdout(io.StringIO()) as said:
                    code = against.main(["--results", kept("here", here), "--out", out, "--workflow", workflow, "--mends", mends]
                                        + (["--branch", kept("branch", branch), "--branch-at", "0123456789abc"] if branch is not None else []))
            finally:
                against.play_again = was
            return code, said.getvalue(), played, against.results([out])

    def test_a_scene_red_on_the_branch_too_is_nobodys_red_and_says_who_mends_it(self):
        code, said, played, _ = self.told({"one": self.red, "made --seed 1": self.ok, "made --seed 2": self.ok},
                                          {"one": self.red, "made --seed 1": self.ok, "made --seed 2": self.ok})
        self.assertEqual((code, played), (0, []))
        self.assertIn("| `one` | asleep | Quiet: it sleeps |", said)

    def test_a_scene_green_there_and_red_here_twice_is_red_by_its_number(self):
        code, said, played, _ = self.told({"one": self.ok, "made --seed 1": self.ok, "made --seed 2": self.red},
                                          {"one": self.ok, "made --seed 1": self.red, "made --seed 2": self.ok})
        self.assertEqual((code, played), (1, ["made --seed 2"]))
        self.assertIn("- `made --seed 2`: asleep (played twice)", said)
        self.assertIn("Red on the branch and green here: `made --seed 1`", said)

    def test_green_the_second_time_is_no_red_and_is_said(self):
        code, said, _, kept = self.told({"one": self.red, "made --seed 1": self.ok, "made --seed 2": self.ok},
                                        {scene: self.ok for scene in ("one", "made --seed 1", "made --seed 2")}, again={"one": self.ok})
        self.assertEqual(code, 0)
        self.assertIn("Red once, and green when played again, so not counted: `one` (asleep)", said)
        self.assertEqual(kept["one"]["code"], 0)

    def test_what_no_machine_played_is_played_now_or_is_red(self):
        green = {scene: self.ok for scene in ("one", "made --seed 1", "made --seed 2")}
        code, _, played, kept = self.told({"made --seed 1": self.ok}, green, again={"one": self.ok, "made --seed 2": self.ok})
        self.assertEqual((code, played, len(kept)), (0, ["one", "made --seed 2"], 3))
        code, said, played, kept = self.told({"made --seed 1": self.ok, "made --seed 2": self.red}, green, again={"one": "no time", "made --seed 2": self.ok})
        # What is red here has a result to be weighed again, so it goes first.
        self.assertEqual((code, played, sorted(kept)), (1, ["made --seed 2", "one"], ["made --seed 1", "made --seed 2"]))
        self.assertIn("- `one`: never played here, and there was no time left for it", said)

    def test_what_was_never_green_there_and_a_branch_with_no_run_are_no_red(self):
        code, said, _, _ = self.told({"made --seed 1": self.ok}, {"one": self.red, "made --seed 1": self.ok})
        self.assertEqual(code, 0)
        self.assertIn("Without a result, which says nothing of the change: `one`, `made --seed 2`", said)
        code, said, _, _ = self.told({"one": self.red}, None)
        self.assertEqual(code, 0)
        self.assertIn("nothing here is called red", said)

    def test_a_new_scene_that_is_red_wants_a_name(self):
        code, said, _, _ = self.told({"one": self.red, "made --seed 1": self.red}, {"made --seed 2": self.red})
        self.assertEqual(code, 1)
        self.assertIn("Missing: `made --seed 1`\n", said)
        code, _, _, _ = self.told({"one": self.red, "made --seed 1": self.ok}, {"made --seed 2": self.red})
        self.assertEqual(code, 0)

    def test_no_time_left_is_still_red(self):
        second, left = against.play_again(["one"], 0, "/nowhere", play=lambda scene: self.ok)
        self.assertEqual((second, left), ({}, ["one"]))

    def test_every_scene_of_the_workflow_is_one_of_ours_and_asked_for_once(self):
        with open(against.WORKFLOW) as text:
            text = text.read()
        scenes = against.asked_for(text)
        self.assertEqual(len(scenes), len(re.findall(r"if: matrix\.part == \d", text)))
        self.assertEqual(len(scenes), len(set(scenes)))
        self.assertEqual([scene for scene in scenes if scene.split()[0] not in runner.SCENES and scene.split()[0] not in runner.GONE], [])
        with open(against.MENDS) as mends:
            self.assertLessEqual(set(json.load(mends)) - {"_"}, set(scenes))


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
