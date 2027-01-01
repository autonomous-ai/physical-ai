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


def shown(face, *shapes):
    """The ring's pictures of a move, as the lamp is asked for them."""
    asked = {}

    class Robot:
        def draw(self, poses, step_ms):
            return asyncio.get_running_loop().create_task(asyncio.sleep(0))

        def light(self, colour, **light):
            asked.update(light)

    async def play():
        await Flow([*shapes, (12, {})], [(0, flow.glow("white"))]).play(Robot(), face=face)

    asyncio.run(play())
    return asked["frames"]


@pytest.mark.parametrize("face", flow.FACES)
def test_a_face_shuts_part_of_the_ring_and_gives_it_back(face):
    plain, eye = shown(None, (4, {}), (8, {})), shown(face, (4, {}), (8, {}))
    assert len(eye) == len(plain) and eye[0] == plain[0] and eye[-1] == plain[-1]
    assert all(0 <= colour <= flow.BRIGHTEST for picture in eye for pixel in picture for colour in pixel)
    middle = [sum(pixel) for pixel in eye[len(eye) // 2]]
    top, bottom = middle[0], middle[flow.PIXELS // 2]
    if face == "smile":
        assert bottom < top / 2  # the lower lid is pushed up
    if face in ("shy", "heavy"):
        assert top < bottom / 2  # the upper lid hangs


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
