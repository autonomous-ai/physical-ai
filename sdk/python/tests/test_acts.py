"""Acts: the poses and rhythms of the lamp's library, the motion between them, and one act's lines."""

import itertools
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import textwrap
import time

import pytest

from pai_act import motion
from pai_act.__main__ import acts
from pai_act.flow import Flow, weave

ROOT = Path(__file__).resolve().parents[3]
LAMP = ROOT / "os/acts"
SRC = Path(__file__).resolve().parents[1] / "src"
MOVES = (ROOT / "os/crates/body/src/moves.rs").read_text()


def numbers(name):
    """A row of numbers as pai-body's moves.rs has it."""
    row = re.search(rf"pub const {name}: \[\w+; 5\] = \[([^]]+)\]", MOVES).group(1)
    return [float(number.replace("_", "")) for number in row.split(",")]


FASTEST, CEILING = numbers("FASTEST"), numbers("CEILING")


def taken_by_the_body(frames, step_ms=motion.STEP_MS):
    """moves.rs' check_reach, as a lamp with its own reach map takes a move."""
    assert frames[0] == frames[-1] == [0] * 5
    assert 1500 <= (len(frames) - 1) * step_ms <= 20_000
    for a, b in zip(frames, frames[1:]):
        for joint in range(5):
            assert isinstance(b[joint], int) and abs(b[joint]) <= CEILING[joint]
            assert abs(b[joint] - a[joint]) <= FASTEST[joint] * step_ms / 1000 + 2


def fits_every_lamp(frames):
    """As far as a lamp without a reach map of its own goes (pai-body's GESTURE_REACH): the head's pitch, the arm, and
    the head's roll with the base's turn. A lamp that goes further takes it too."""
    assert max(abs(frame[0]) for frame in frames) <= 200
    assert max(abs(count) for frame in frames for count in frame[3:]) <= 360
    assert max(abs(frame[2]) for frame in frames) <= 250
    assert max(abs(frame[1]) + abs(frame[2]) for frame in frames) <= 470


@pytest.fixture
def lamp():
    return motion.Library(LAMP)


def one(library, *poses, **how):
    moves = library.moves(list(poses), **how)
    for frames in moves:
        taken_by_the_body(frames)
    assert len(moves) == 1
    return moves[0]


@pytest.mark.parametrize("kind", ["poses", "rhythms"])
def test_every_file_says_what_it_shows(lamp, kind):
    assert lamp.files(kind)
    for name in lamp.files(kind):
        assert lamp._file(kind, name)["line"].endswith(".")
        lamp.pose(name) if kind == "poses" else lamp.rhythm(name)


@pytest.mark.parametrize("joint", motion.JOINTS)
def test_a_joint_goes_to_its_ends_and_no_further(lamp, joint):
    place, sign, *ends, _ = motion.JOINTS[joint]
    for end in ends:
        far = max((frame[place] for frame in one(lamp, {joint: end * 5})), key=abs)
        assert far == round(sign * end * motion.COUNTS)


def test_poses_follow_each_other_and_a_joint_not_named_stays(lamp):
    frames = one(lamp, {"turn": 30, "up": 10}, {"left": 30})
    left = min(frames, key=lambda frame: frame[2])
    assert (left[2], left[0]) == (-341, -114)


def test_every_pose_and_rhythm_fits_every_lamp(lamp):
    for pose in lamp.files("poses"):
        fits_every_lamp(one(lamp, pose))
    for rhythm in lamp.files("rhythms"):
        fits_every_lamp(one(lamp, {"with": rhythm}))
    # From one still pose to another too. A rhythm on top of a turn adds to it: that is its act's to see.
    still = [pose for pose in lamp.files("poses") if "with" not in lamp.pose(pose)]
    for a, b in itertools.product(still, repeat=2):
        fits_every_lamp(one(lamp, a, b))


def test_what_is_added_to_a_pose_bends_it(lamp):
    bent = lamp.pose({"pose": "droop", "left": 30, "down": 10, "hold": 1})
    assert (bent["turn"], bent["nod"], bent["hold"]) == (-30, -27, 1)
    # A pose is the whole outline: after one turned aside it faces ahead again.
    assert motion.counts({j: v for j, v in lamp.pose("peek_far").items()}) in one(lamp, "aside_left", "peek_far")


def test_any_two_poses_fit_one_move(lamp):
    for a, b in itertools.product(lamp.files("poses"), repeat=2):
        one(lamp, {"pose": a, "hold": 3}, {"pose": b, "hold": 3})


def test_what_a_file_asks_for_is_what_comes(lamp):
    at = motion.counts(motion.STILL | {"turn": 30})
    held = lamp.moves([{"left": -30, "hold": 12}])[0]
    assert 12_000 <= held.count(at) * motion.STEP_MS <= 12_200
    slow = lamp.moves([{"left": -30, "seconds": 8}])[0]
    assert 7_600 <= slow.index(at) * motion.STEP_MS <= 8_000  # the last tenths of a degree round off
    small, big = (lamp.moves([{"with": {"hips": much}}])[0] for much in (0.5, 2))
    assert max(map(max, big)) > 2 * max(map(max, small))
    with pytest.raises(ValueError, match="beat"):
        lamp.moves([{"with": "hips", "beat": 0}])


def test_a_hold_is_whole_or_it_is_refused(lamp):
    at = motion.counts(motion.STILL | {"turn": 30})
    for hold in (25, 190, 600, 36_000, float("inf")):
        with pytest.raises(motion.TooLong, match="at most 20 s"):
            lamp.moves([{"left": -30, "hold": hold}])
    parted = lamp.moves([{"left": -30, "hold": 5}] * 6)
    assert sum(frames.count(at) for frames in parted) * motion.STEP_MS >= 30_000
    for frames in parted:
        taken_by_the_body(frames)


def test_any_pose_takes_any_rhythms(lamp):
    for pose in lamp.files("poses"):
        for some in itertools.combinations(lamp.files("rhythms"), 2):
            one(lamp, {"pose": pose, "with": list(some)})
    one(lamp, {"pose": "tall", "seconds": 0.2, "with": list(lamp.files("rhythms")), "beat": 1})


def test_with_hips_the_base_swings_and_the_face_stays(lamp):
    frames = one(lamp, "hips")
    assert all(abs(frame[1] + frame[2]) <= 25 for frame in frames)
    sides = [frame[2] > 0 for frame in frames if abs(frame[2]) > 150]
    assert sum(a != b for a, b in zip(sides, sides[1:])) >= 5


def test_a_rhythm_goes_on_while_the_pose_changes(lamp):
    frames = one(lamp, {"pose": "tall", "seconds": 4, "with": ["hips", "head"], "hold": 1})
    rising = [frame[2] for frame in frames if 200 < frame[4] < 600]
    assert min(rising) < -80 and max(rising) > 80


def test_a_recording_plays_as_it_is_or_smaller_and_quicker(tmp_path):
    (tmp_path / "recordings").mkdir()
    file = {"name": "nod", "line": "It nods.", "step_ms": 50, "frames": [[0] * 5, [40, 0, -30, 0, 9], [0] * 5]}
    (tmp_path / "recordings/nod.json").write_text(json.dumps(file))
    library = motion.Library(LAMP, tmp_path)
    assert library.recording("nod") == (file["frames"], 50)
    assert library.recording("nod", size=0.5, speed=2) == ([[0] * 5, [20, 0, -15, 0, 4], [0] * 5], 25)


def test_more_than_one_move_holds_is_parted(lamp):
    poses = [{"turn": side * 100} for side in (1, -1) * 4]
    moves = lamp.moves(poses)
    assert len(moves) > 1
    for frames in moves:
        taken_by_the_body(frames)


def test_a_slower_pace_takes_longer_and_still_fits(lamp):
    piece = [{"pose": "tall", "seconds": 1, "with": "hips", "hold": 1}, {"pose": "crouch"}]
    slow, usual, quick = (sum(lamp.moves(piece, pace=pace), []) for pace in (0.5, 1, 1.3))
    assert len(slow) > len(usual) > len(quick)
    for pose in lamp.files("poses"):
        for frames in lamp.moves([{"pose": pose, "with": list(lamp.files("rhythms"))}, "recoil"], pace=0.5):
            taken_by_the_body(frames)


@pytest.mark.parametrize("wrong", ["heroic", {"yaw": 3}, {"pose": "tall", "with": "moonwalk"}, [0.1, 0, 0, 0, 0]])
def test_what_is_wrong_is_said(lamp, wrong):
    with pytest.raises(ValueError, match="there are|a pose is"):
        lamp.moves([wrong])
    with pytest.raises(ValueError, match="needs a pose"):
        lamp.moves([])


# ---- one act


class Script:
    """The runner, with this test in pai-act's place."""

    def __init__(self, *folders, **wanted):
        self.run = subprocess.Popen(
            [sys.executable, "-m", "pai_act", *map(str, folders)], env={"PYTHONPATH": str(SRC)},
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        self.say(wanted)

    def say(self, line):
        self.run.stdin.write(json.dumps(line) + "\n")
        self.run.stdin.flush()

    def hear(self):
        return json.loads(self.run.stdout.readline())

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.run.kill()
        self.run.communicate()


def added(folder, name, body):
    (folder / "acts").mkdir(exist_ok=True)
    (folder / "acts" / f"{name}.py").write_text(textwrap.dedent(body))
    return folder


def test_the_list_has_each_act_and_runs_none(tmp_path):
    added(tmp_path, "wave", 'raise SystemExit("run")\nasync def wave(robot):\n    """It waves.\n\n    More."""\n')
    added(tmp_path, "broken", "async def broken(robot:\n")
    added(tmp_path, "silent", "async def silent(robot):\n    pass\n")
    added(tmp_path, "dance_529", 'async def dance_529(robot):\n    """Another one."""\n')
    added(tmp_path, "bent", 'async def bent(robot):\n    "It bends."\n    await robot.move("odd")\n')
    (tmp_path / "poses").mkdir()
    (tmp_path / "poses/odd.json").write_text("[1]")
    with Script(LAMP, tmp_path, list=True) as script:
        listed = {act["name"]: act["line"] for act in script.hear()["acts"]}
        assert script.run.wait(10) == 0
        journal = script.run.stderr.read()
    assert (listed["wave"], listed["dance_529"]) == ("It waves.", "Another one.")
    assert not {"broken", "silent", "bent"} & set(listed)
    assert "broken.py is no act" in journal and "silent.py is no act" in journal


def test_an_act_says_how_the_voice_says_its_words(tmp_path):
    body = 'async def {0}(robot):\n    """It does."""\n'
    added(tmp_path, "hush", 'VOICE = "whispers"\n' + body.format("hush"))
    added(tmp_path, "gape", 'VOICE = "yawning"\n' + body.format("gape") + '    await robot.move({"down": 5})\n')
    added(tmp_path, "worked", 'VOICE = "a" + "b"\n' + body.format("worked"))
    told = {act["name"]: act for act in acts(motion.Library(LAMP, tmp_path))}
    assert (told["hush"]["voice"], told["hush"]["voice_only"]) == ("whispers", True)
    assert told["gape"]["voice"] == "yawning" and "voice_only" not in told["gape"]
    assert not {"voice", "voice_only"} & set(told["worked"])


def test_two_robots_can_tell_that_their_act_is_the_same(tmp_path):
    added(tmp_path, "sway", """
        OPEN = True

        async def sway(robot):
            "It sways."
            await robot.move("tall", {"left": 5, "with": "hips"})
    """)
    added(tmp_path, "nod", """
        async def nod(robot):
            "It nods."
            await robot.move({"down": 5})
    """)

    def told():
        return {act["name"]: act for act in acts(motion.Library(LAMP, tmp_path))}

    first = told()
    assert first["sway"]["open"] is True and "open" not in first["nod"]
    assert all(re.fullmatch("[0-9a-f]{64}", act["digest"]) for act in first.values())
    assert first == told()
    (tmp_path / "rhythms").mkdir()
    (tmp_path / "rhythms/hips.json").write_text((LAMP / "rhythms/hips.json").read_text() + " ")
    then = told()
    assert then["sway"]["digest"] != first["sway"]["digest"]
    assert then["nod"] == first["nod"]


def test_an_act_asks_line_by_line_and_a_light_goes_beside_a_move(tmp_path):
    added(tmp_path, "shy", '''
        async def shy(robot, colour):
            """It sinks back."""
            print("to the journal")
            sinking = robot.move("small")
            robot.light(colour, level=2, beside=sinking)
            robot.gesture("nod", level=3)
    ''')
    with Script(LAMP, tmp_path, act="shy", args={"colour": "pink"}) as script:
        light, move = script.hear(), script.hear()
        assert light == {"id": "light", "action": {"kind": "light", "what": "pink", "args": {"level": 2}}, "with": move["id"]}
        assert move["action"] == {"kind": "body", "what": "drawn"}
        taken_by_the_body(move["drawn"]["frames"], move["drawn"]["step_ms"])
        script.say({"id": move["id"], "went": "did"})
        nod = script.hear()
        assert nod["action"] == {"kind": "body", "what": "nod", "args": {"level": 3}}
        # The act is over when the last thing it asked is.
        script.say({"id": nod["id"], "went": "did"})
        assert script.hear() == {"done": True}
        assert script.run.wait(10) == 0


MEOW = '''
    async def cat(robot):
        """It meows."""
        stretch = robot.move("small")
        robot.say("[sleepy, soft] Mrrrow?", beside=stretch)
        end = await robot.say("Prrrr.")
        robot.say(f"[quiet] {end}, {end.why}")
'''


def test_an_act_says_something_with_its_own_voice(tmp_path):
    added(tmp_path, "cat", MEOW)
    with Script(LAMP, tmp_path, act="cat") as script:
        move, beside = script.hear(), script.hear()
        assert beside == {"id": beside["id"], "with": move["id"],
                          "action": {"kind": "talk", "what": "[sleepy, soft] Mrrrow?"}}
        # One without a move comes after the one before it, and one left out leaves the act going.
        script.say({"id": beside["id"], "went": "did"})
        purr = script.hear()
        assert purr == {"id": purr["id"], "action": {"kind": "talk", "what": "Prrrr."}}
        script.say({"id": purr["id"], "went": "dropped", "why": "busy"})
        last = script.hear()
        assert last["action"]["what"] == "[quiet] dropped, busy"
        # The act is over when its moves and its sounds are.
        script.say({"id": move["id"], "went": "did"})
        script.say({"id": last["id"], "went": "cut", "why": "cancelled"})
        assert script.hear() == {"done": True}


def test_the_list_has_what_an_act_says_itself(tmp_path):
    added(tmp_path, "cat", MEOW)
    added(tmp_path, "purr", 'VOICE = "purring"\nasync def purr(robot):\n    """It purrs."""\n    robot.say("Prr.")\n    robot.say("Prr.")\n')
    told = {act["name"]: act for act in acts(motion.Library(LAMP, tmp_path))}
    assert told["cat"]["says"] == ["[sleepy, soft] Mrrrow?", "Prrrr."]
    # It has something to say, so it is played, though it waits for nothing.
    assert told["purr"]["says"] == ["Prr."] and "voice_only" not in told["purr"]
    assert "says" not in told["nod"]


def test_a_reflex_sounds_without_words_and_says_what_it_is():
    told = {act["name"]: act for act in acts(motion.Library(LAMP))}
    for name, sound in [("hm", "hm"), ("falling_asleep", "breath"), ("waking", "waking")]:
        assert told[name]["reflex"] and "voice_only" not in told[name]
        with Script(LAMP, act=name) as script:
            asked = script.hear()
            assert asked == {"id": asked["id"], "action": {"kind": "talk", "what": sound, "args": {"sound": sound}}}
            script.say({"id": asked["id"], "went": "did"})
            assert script.hear() == {"done": True}
    assert "reflex" not in told["nod"]


def test_a_recording_goes_straight_and_a_drawn_move_smoothly():
    for name, path in [("nod", "straight"), ("dance_529", None)]:
        with Script(LAMP, act=name) as script:
            while "drawn" not in (ask := script.hear()):
                pass
            assert ask["drawn"].get("path") == path


def test_a_move_cut_ends_the_act_there():
    with Script(LAMP, act="dance_529") as script:
        while "drawn" not in (ask := script.hear()):
            pass
        script.say({"id": ask["id"], "went": "cut", "why": "hand"})
        lines = [json.loads(line) for line in script.run.stdout]
        assert lines[-1] == {"failed": "cut: hand", "id": "1"} and len(lines) <= 2
        assert not any("drawn" in line for line in lines)
        assert script.run.wait(10) == 1


@pytest.mark.parametrize(("ends", "last"), [
    (["did", "failed", "did"], {"done": True}),
    (["did", "did", "failed"], {"done": True}),
    (["failed", "failed", "failed"], {"failed": "failed: servo", "id": "3"}),
    (["failed", "dropped"], {"failed": "dropped: servo", "id": "2"}),
])
def test_an_act_goes_on_past_a_move_that_came_up_short(tmp_path, ends, last):
    added(tmp_path, "three", """
        async def three(robot):
            \"\"\"Three nods.\"\"\"
            for _ in range(3):
                await robot.gesture("nod")
    """)
    with Script(tmp_path, act="three") as script:
        for went in ends:
            script.say({"id": script.hear()["id"], "went": went} | ({} if went == "did" else {"why": "servo"}))
        assert script.hear() == last


@pytest.mark.parametrize("body", ["await robot.move('tall')", "while True: pass"])
def test_the_lines_closed_stop_it_at_once(tmp_path, body):
    added(tmp_path, "long", f'async def long(robot):\n    """Long."""\n    robot.light("red")\n    {body}\n')
    with Script(LAMP, tmp_path, act="long") as script:
        script.hear()
        script.run.stdin.close()
        assert script.run.wait(10) == 0
        assert '"done"' not in script.run.stdout.read()
        script.run.stdin = None


@pytest.mark.parametrize(("name", "why"), [("nowhere", "no act 'nowhere'"), ("wrong", "ZeroDivisionError")])
def test_an_act_that_is_not_there_or_fails_says_why(tmp_path, name, why):
    added(tmp_path, "wrong", 'async def wrong(robot):\n    """Wrong."""\n    1 / 0\n')
    with Script(tmp_path, act=name) as script:
        assert why in script.hear()["failed"]
        assert script.run.wait(10) == 1


def behind(goals, step_ms, acceleration=5000, speed=1000):
    """The most counts a motor is behind the way it is sent, one that speeds up as slowly as some lamps' do
    (body.rs, ACCELERATION_CAP_KNOWN_LOW). It runs as the virtual lamp's do (sim/src/servo.rs)."""
    at = velocity = most = 0.0
    for a, b in zip(goals, goals[1:]):
        for ms in range(step_ms):
            gap = a + (b - a) * ms / step_ms - at
            most = max(most, abs(gap))
            wanted = math.copysign(min(speed, math.sqrt(2 * acceleration * abs(gap))), gap)
            velocity += max(-acceleration / 1000, min(acceleration / 1000, wanted - velocity))
            at += gap if abs(velocity / 1000) >= abs(gap) and velocity * gap > 0 else velocity / 1000
    return most


def test_the_529_waits_with_its_second_colour_until_the_body_has_begun():
    """The lamp looks to who called first, 0.9 s, and only then dances: the colours go by the dance, not by the ask."""
    with Script(LAMP, act="dance_529") as script:
        first, move = script.hear(), script.hear()
        assert "drawn" in move and first["with"] == move["id"]
        time.sleep(1.2)
        began = time.monotonic()
        script.say({"id": move["id"], "begins": True})
        second = script.hear()
        assert second["action"]["kind"] == "light" and "with" not in second
        assert 0.8 < time.monotonic() - began < 1.4, "two beats after the dance began"


def test_the_529_plays_its_two_parts_with_a_colour_every_two_beats():
    with Script(LAMP, act="dance_529") as script:
        parts, lights = [], [0]
        while "done" not in (line := script.hear()):
            if "drawn" not in line:
                lights[-1] += 1
                continue
            frames, step_ms = line["drawn"]["frames"], line["drawn"]["step_ms"]
            taken_by_the_body(frames, step_ms)
            fits_every_lamp(frames)
            # The body lets a move go once a joint of the head stays 150 behind (GESTURE_TRACKING).
            assert max(behind([frame[joint] for frame in frames], step_ms) for joint in range(3)) < 120
            parts.append(round((len(frames) - 1) * step_ms / 1000, 1))
            script.say({"id": line["id"], "begins": True})
            # The move ends in the time it takes.
            if len(parts) < 3:
                while sum(lights) < (6, 13)[len(parts) - 1]:
                    assert script.hear()["action"]["kind"] == "light"
                    lights[-1] += 1
            script.say({"id": line["id"], "went": "did"})
        assert parts[:2] == [5.5, 6.5] and len(parts) == 3
        assert sum(lights) == 14


def test_a_woven_body_has_one_joint_on_its_way_while_another_turns():
    ways = {"turn": [(1, 5, 20), (6, 10, 0)], "nod": [(2, 6, -10), (7, 11, 0)]}
    eased, even = weave(12, **ways), weave(12, ramps={"nod": 0.2}, **ways)
    assert eased[-1] == even[-1] == (12, {})
    soft, quick = dict(eased[:-1]), dict(even[:-1])
    assert soft[1] == {"turn": 0, "nod": 0} and soft[5.5]["turn"] == 20 and soft[6.5]["nod"] == -10
    assert 0 < soft[3]["turn"] < 20 and -10 < soft[3]["nod"] < 0, "both are on their way"
    # A ramp is its own joint's: the same way in the same time, at one pace between a short start and a short end.
    assert [shape["turn"] for shape in quick.values()] == [shape["turn"] for shape in soft.values()]
    paces = [quick[beat + 0.5]["nod"] - quick[beat]["nod"] for beat in (3, 3.5, 4, 4.5)]
    assert max(paces) - min(paces) < 1e-9 and quick[6.5]["nod"] == -10
    assert soft[2.5]["nod"] > quick[2.5]["nod"], "it leaves sooner"
    for body in (eased, even):
        flow = Flow(body, beat=1, follow=0)
        taken_by_the_body([motion.counts(pose) for pose in flow.poses], flow.step_ms)


def test_a_light_over_time_is_sent_whole(tmp_path):
    added(tmp_path, "glow", '''
        async def glow(robot):
            """It glows."""
            robot.light("red", frames=[[(0, 0, 0)], [(200, 0, 0)] * 32], step_ms=500)
    ''')
    with Script(LAMP, tmp_path, act="glow") as script:
        light = script.hear()
        assert light["action"] == {"kind": "light", "what": "red", "args": {}}
        assert light["drawn"] == {"step_ms": 500, "frames": [[[0, 0, 0]], [[200, 0, 0]] * 32]}
        assert script.hear() == {"done": True}


@pytest.mark.parametrize(("name", "lasts"), [("light_show", 30), ("light_show_calm", 50), ("light_show_music", 48)])
def test_a_light_show_moves_with_its_ring_for_the_whole_show(name, lasts):
    elapsed = 0
    previous = None
    brightness = []
    with Script(LAMP, act=name) as script:
        while "done" not in (light := script.hear()):
            assert light["action"]["kind"] == "light"
            move = script.hear()
            assert move["action"]["kind"] == "body" and light["with"] == move["id"]
            frames, step = move["drawn"]["frames"], move["drawn"]["step_ms"]
            taken_by_the_body(frames, step)
            fits_every_lamp(frames)
            assert all(frame[1] == 0 for frame in frames)
            assert all(max(abs(frame[j]) for frame in frames) > 20 for j in (0, 2, 3, 4))
            ring = light["drawn"]
            duration = (len(frames) - 1) * step
            assert duration == (len(ring["frames"]) - 1) * ring["step_ms"] >= 2000
            if previous is not None:
                assert previous == ring["frames"][0]
            previous = ring["frames"][-1]
            for i, pixels in enumerate(ring["frames"]):
                assert len(pixels) == 32 and 0 <= min(map(min, pixels)) <= max(map(max, pixels)) <= 120
                brightness.append((sum(map(sum, pixels)) / 96, elapsed + i * ring["step_ms"]))
            elapsed += duration
            script.say({"id": move["id"], "went": "did"})
    assert elapsed == lasts * 1000
    peak, when = max(brightness)
    if name == "light_show":
        assert peak > 100 and when == 24000
        assert all(red > green > blue for red, green, blue in previous)
    elif name == "light_show_calm":
        assert brightness[0][0] < 3 and brightness[-1][0] < 8
        assert 34000 <= when <= 36000 and peak > 35
    else:
        assert 24000 < when < 36000 and peak > 80


@pytest.mark.parametrize("name", ["light_show", "light_show_calm", "light_show_music"])
def test_a_cut_stops_the_light_show_before_the_next_phrase(name):
    with Script(LAMP, act=name) as script:
        light, move = script.hear(), script.hear()
        assert light["with"] == move["id"]
        script.say({"id": move["id"], "went": "cut"})
        assert script.hear() == {"failed": "cut", "id": move["id"]}


def test_every_available_act_of_the_lamp_has_its_line(lamp, capsys):
    files = {file.stem for file in (LAMP / "acts").glob("*.py")}
    later = json.loads((LAMP / "later.json").read_text())
    assert later.keys() <= files and all(reason.strip() for reason in later.values())
    names = [act["name"] for act in acts(lamp)]
    assert names == sorted(files - later.keys())
    assert not capsys.readouterr().err


def test_an_added_copy_cannot_offer_or_play_an_act_kept_for_later(tmp_path):
    later = json.loads((LAMP / "later.json").read_text())
    (tmp_path / "later.json").write_text("{}")
    for name in later:
        added(tmp_path, name, f'async def {name}(robot):\n    """Local copy."""\n')
    library = motion.Library(LAMP, tmp_path)
    assert not later.keys() & {act["name"] for act in acts(library)}
    for name in later:
        with Script(LAMP, tmp_path, act=name) as script:
            assert script.hear() == {"failed": f"there is no act {name!r}"}
            assert script.run.wait(10) == 1


def test_clearing_one_dance_returns_only_that_dance(tmp_path):
    later = json.loads((LAMP / "later.json").read_text())
    available = motion.Library(LAMP).files("acts", ".py").keys()
    for cleared in later:
        (tmp_path / "later.json").write_text(json.dumps({k: v for k, v in later.items() if k != cleared}))
        assert motion.Library(tmp_path, LAMP).files("acts", ".py").keys() == available | {cleared}


@pytest.mark.parametrize("speed", [0.5, 0.8, 1])
def test_a_sigh_asked_slowly_is_one_move_that_leaves_time_to_stand_up(speed):
    """The body is held for 20 s, and a folded lamp takes up to 6 of them to stand up."""
    lasted = []
    with Script(LAMP, act="sigh", args={"speed": speed}) as script:
        while "done" not in (line := script.hear()):
            assert "failed" not in line
            if line["action"]["kind"] == "body":
                lasted.append((len(line["drawn"]["frames"]) - 1) * line["drawn"]["step_ms"])
                script.say({"id": line["id"], "went": "did"})
        assert script.run.wait(10) == 0
    assert len(lasted) == 1 and lasted[0] <= 13_000


@pytest.mark.parametrize(
    ("name", "args"),
    [
        ("bob", {}),
        ("lean", {}),
        ("peek", {}),
        ("confused", {}),
        ("playful", {}),
        ("delight", {"size": 0.5, "speed": 0.8}),
        ("delight", {"size": 0.6, "speed": 1.6}),
        ("droop", {"size": 0.5}),
        ("doze", {}),
        ("recoil", {}),
        ("shrink", {}),
        ("hide", {}),
    ],
)
def test_a_medium_feelings_move_is_seen_and_fits_every_lamp(name, args):
    """As pai-expression asks for each (gesture.rs, AT_MEDIUM)."""
    farthest = 0
    with Script(LAMP, act=name, args=args) as script:
        while "done" not in (line := script.hear()):
            assert "failed" not in line
            if line["action"]["kind"] == "body":
                taken_by_the_body(line["drawn"]["frames"], line["drawn"]["step_ms"])
                fits_every_lamp(line["drawn"]["frames"])
                farthest = max(farthest, *(abs(count) for frame in line["drawn"]["frames"] for count in frame))
                script.say({"id": line["id"], "went": "did"})
        assert script.run.wait(10) == 0
    # Who watched the films saw 11 degrees and more, and not 3 to 6 (#12872). `playful` stays as its designer
    # drew it (the PM, 26 Dec, #12964), which is 10.5 on the axis that goes farthest.
    seen = 10.5 if name == "playful" else 11
    assert farthest * 360 / 4096 >= seen


@pytest.mark.parametrize(
    ("name", "speed"),
    [("droop", 0.5), ("sway", 0.5), ("recoil", 0.5), ("hide", 0.5), ("tilt", 0.5), ("tilt", 0.8), ("tilt", 1)],
)
def test_asked_slowly_a_move_still_leaves_time_to_stand_up_first(name, speed):
    """The body is held for 20 s, and a folded lamp takes up to 6 of them to stand up."""
    lasted = []
    with Script(LAMP, act=name, args={"speed": speed}) as script:
        while "done" not in (line := script.hear()):
            assert "failed" not in line
            if line["action"]["kind"] == "body":
                fits_every_lamp(line["drawn"]["frames"])
                lasted.append((len(line["drawn"]["frames"]) - 1) * line["drawn"]["step_ms"])
                script.say({"id": line["id"], "went": "did"})
        assert script.run.wait(10) == 0
    assert len(lasted) == 1 and lasted[0] <= 13_000
