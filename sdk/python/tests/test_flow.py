"""Flow: a move with no corner in it, its light on the same clock, and nothing a lamp can't take."""

import asyncio
import math

import pytest

from pai_act import flow, motion
from pai_act.flow import Flow
from pai_act.robot import End, NotDone, Robot
from test_acts import LAMP, fits_every_lamp, taken_by_the_body

LOW = {"shoulder": -26, "elbow": -30, "nod": -14}
HIGH = {"shoulder": 20, "elbow": 30, "nod": 12, "sway": 12, "dip": 4}


def frames(one):
    return [motion.counts(pose) for pose in one.poses]


@pytest.mark.parametrize("size", [0.5, 1, 1.5, 3])
@pytest.mark.parametrize("beat", [0.25, 0.46, 0.9])
def test_every_lamp_takes_it_at_any_size_and_tempo(size, beat):
    one = Flow([(2, LOW), (3, LOW), (5, HIGH), (9, HIGH), (12, {})], beat=beat, size=size)
    taken_by_the_body(frames(one), one.step_ms)
    fits_every_lamp(frames(one))


@pytest.mark.parametrize("tips", [{"shoulder": -22, "elbow": 31}, {"shoulder": -26, "elbow": 30, "nod": 12}, {"shoulder": 24, "elbow": -30, "nod": -17}])
def test_where_the_lamp_would_tip_the_arm_goes_less_far(tips):
    one = Flow([(3, tips), (5, tips), (8, {})])
    ways = [flow.weight_mm(pose) for pose in one.poses]
    assert min(ways)[0] >= -flow.BACK_MM and max(way[1] for way in ways) <= flow.FORWARD_MM
    assert max(abs(way) for way in flow.weight_mm(tips)) > flow.BACK_MM


def test_the_weight_is_the_bodys_own_sum(monkeypatch):
    monkeypatch.setattr(flow, "LOOKS", (0.0,))
    for (shoulder, elbow, nod), mm in {(-22, 31, 0): -27.69, (-26, 30, 12): -31.66, (24, -30, -17): 21.84, (-26, -30, -14): -8.51}.items():
        assert flow.weight_mm({"shoulder": shoulder, "elbow": elbow, "nod": nod})[0] == pytest.approx(mm, abs=0.1)  # cog::off_axis_mm


@pytest.mark.parametrize("end", ["failed", "dropped", "cut"])
def test_nothing_more_is_said_once_the_move_is_not_made(end):
    said, asks = [], []
    robot = Robot(motion.Library(LAMP), asks.append)

    async def act():
        one = Flow([(3, LOW), (6, {})], [(0, flow.glow("warm"))])
        one.play(robot)
        await asyncio.sleep(0)
        robot.ended("1", End(end, "no"))
        for beat in (1, 2, 3):
            await one.at(beat)
            said.append(beat)

    with pytest.raises(NotDone):
        asyncio.run(act())
    assert said == []


def test_a_beat_is_counted_from_when_the_body_begins_the_move():
    robot = Robot(motion.Library(LAMP), lambda ask: None)

    async def act():
        one = Flow([(3, LOW), (6, {})], beat=0.4)
        one.play(robot)
        loop = asyncio.get_running_loop()
        beat = asyncio.create_task(one.at(1))
        await asyncio.sleep(3 * one.beat)
        assert not beat.done(), "the body looks somewhere else first"
        began = loop.time()
        robot.began("1")
        robot.began("1")  # said twice, it began once
        await beat
        assert loop.time() - began == pytest.approx(one.beat, abs=0.1)
        robot.ended("1", End("did"))
        await one.at(9)

    asyncio.run(act())


def test_two_shapes_alike_are_a_stillness_and_one_between_two_others_is_passed_through():
    still = Flow([(2, LOW), (4, LOW), (6, {})], follow=0)
    middle = [pose["elbow"] for i, pose in enumerate(still.poses) if 2 <= i * still.beats / (len(still.poses) - 1) <= 4]
    assert max(middle) - min(middle) < 0.01
    way = flow._smooth([(0, 0), (1, 5), (2, 10)])
    assert way(1.01) - way(0.99) > 0.05


def test_no_shape_is_overshot():
    way = flow._smooth([(0, 0), (1, 10), (1.5, 11), (4, -20), (5, 0)])
    assert max(way(i / 100) for i in range(500)) <= 11 and min(way(i / 100) for i in range(500)) >= -20


def test_a_quick_swing_gets_smaller_and_keeps_its_beat():
    one = Flow([(1, {"sway": 20, "side": 0.5}), (6, {}), (8, {})], beat=0.4)
    assert one.beat == pytest.approx(0.4, abs=0.02)


def test_the_light_is_as_long_as_the_move_and_within_the_rings_ceiling():
    asked = {}

    class Robot:
        def draw(self, poses, step_ms):
            return asyncio.get_running_loop().create_task(asyncio.sleep(0))

        def light(self, colour, **light):
            asked.update(light, colour=colour)

    paints = [flow.glow("red"), flow.breathe("warm"), flow.run("blue"), flow.run("blue", way=-1), flow.burst("white"),
              flow.fill("green"), flow.twinkle("pink"), flow.halves(flow.glow("red"), flow.glow("blue"))]  # fmt: skip
    one = Flow([(20, LOW), (24, {})], [(i * 3, paint) for i, paint in enumerate(paints)])

    async def play():
        await one.play(Robot())

    asyncio.run(play())
    assert 2 <= len(asked["frames"]) <= 101 and asked["step_ms"] >= 40
    assert (len(asked["frames"]) - 1) * asked["step_ms"] / 1000 == pytest.approx(one.seconds, abs=0.1)
    assert all(len(picture) == 32 and 0 <= min(map(min, picture)) <= max(map(max, picture)) <= 120 for picture in asked["frames"])


@pytest.mark.parametrize("way", [1, -1])
def test_a_run_goes_round_once_in_its_beats(way):
    paint = flow.run("red", 4, back=0, way=way)
    brightest = [max(range(32), key=lambda i: paint(beat, i)[0]) for beat in (0, 1, 2, 3)]
    assert brightest == [0, 8 * way % 32, 16, 24 * way % 32]


def test_a_fill_rises_from_the_bottom():
    paint = flow.fill("red", 4, back=0)
    assert paint(1.2, 16)[0] > 0.5 and paint(1.2, 0)[0] == 0 and math.isclose(paint(4, 0)[0], 0.9)


def test_what_is_wrong_is_said():
    with pytest.raises(ValueError, match="a shape has"):
        Flow([(1, {"wobble": 3})])
    with pytest.raises(ValueError, match="comes after"):
        Flow([(2, LOW), (2, HIGH)])


@pytest.mark.parametrize("name", ["happy_wiggle", "sad", "headshake", "stretching", "scanning"])
def test_a_recordings_light_goes_with_its_body(name):
    asks = []

    async def act():
        flow.lit(Robot(motion.Library(LAMP), asks.append), name, "orange", rest=0.4)
        await asyncio.sleep(0)

    asyncio.run(act())
    light = next(ask for ask in asks if "with" in ask)
    assert light["with"] == next(ask["id"] for ask in asks if "with" not in ask)
    pictures, step_ms = light["drawn"]["frames"], light["drawn"]["step_ms"]
    recorded, its_step = motion.Library(LAMP).recording(name)
    assert 2 <= len(pictures) <= flow.MOST_PICTURES
    assert 0 <= (len(pictures) - 1) * step_ms - (len(recorded) - 1) * its_step < len(pictures)
    # As the body stands at either end, so does the light.
    assert pictures[0] == pictures[-1] == [[48, 16, 0]] * flow.PIXELS
    bright = [sum(pixel[0] for pixel in picture) for picture in pictures]
    ways = [flow._carried(recorded[min(len(recorded) - 1, round(i * step_ms / its_step))]) for i in range(len(pictures))]
    straight = [i for i, (_, aside) in enumerate(ways) if abs(aside) < 3]
    top, bottom = max(straight, key=lambda i: ways[i][0]), min(straight, key=lambda i: ways[i][0])
    if ways[top][0] - ways[bottom][0] > 8:
        assert bright[top] > bright[bottom]
    # Turned to its right, it is brighter on that side: the left as seen from in front.
    far = max(range(len(pictures)), key=lambda i: abs(ways[i][1]))
    if abs(ways[far][1]) > 6:
        left, right = pictures[far][24][0], pictures[far][8][0]
        assert (left > right) == (ways[far][1] > 0)
