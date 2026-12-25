"""Flow: a move with no corner in it, its light on the same clock, and nothing a lamp can't take."""

import asyncio
import math

import pytest

from pai_act import flow, motion
from pai_act.flow import Flow
from test_acts import fits_every_lamp, taken_by_the_body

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
