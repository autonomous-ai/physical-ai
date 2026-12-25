import math
import random

from pai_act.flow import PIXELS, Flow, over, twinkle


def night(beat, i):
    return (0.0, 0.015, 0.09)


async def shooting_star(robot, size=1.0, speed=1.0):
    """Gazes up at a sky of slow stars. One falls: its head follows it all the way across, and it closes its light to make a wish."""
    side = random.choice((-1, 1))
    sky = {"shoulder": 10, "elbow": 26, "nod": 17}
    stars = over(night, twinkle("white", low=0.0, high=0.35, beats=6, share=0.15))

    def star(beat, i):
        """One dazzling head with a long tail, right round the ring."""
        at = beat / 3.6 * (PIXELS + 12) - 2
        behind = at - (i if side > 0 else (PIXELS - i) % PIXELS)
        k = max(0.0, 1 - behind / 24) if behind >= 0 else max(0.0, 1 + behind)
        return (1.0 if k > 0.8 else 0.25 * k, 1.0 if k > 0.8 else 0.5 * k, k)

    def wish(beat, i):
        k = 0.12 + 0.55 * (1 - math.cos(2 * math.pi * min(1.0, beat / 5))) / 2
        return (1.0 * k, 0.72 * k, 0.25 * k)

    high = {"shoulder": 18, "elbow": 28, "nod": 16, "turn": -21 * side, "tilt": -12 * side}
    fallen = {"shoulder": 12, "elbow": -16, "nod": -10, "turn": 21 * side, "tilt": 18 * side}
    gaze = Flow(
        body=[
            (2.4, high), (5, high | {"turn": -18 * side, "tilt": -16 * side}),
            (8.2, fallen), (9, fallen),
            (11, {"shoulder": -6, "elbow": -22, "nod": -15, "turn": 0, "tilt": 0}), (13.2, {"shoulder": -6, "elbow": -22, "nod": -15, "turn": 0, "tilt": 0}),
            (15.6, sky | {"nod": 14, "shoulder": 6, "elbow": 14}), (16.6, sky | {"nod": 14, "shoulder": 6, "elbow": 14}),
            (18.6, {}),
        ],
        light=[(0, stars, 1), (4.6, star, 0.1), (8.4, night, 1), (11, wish, 1), (16, stars, 1.6)],
        beat=0.42 / speed,
        size=size,
    )  # fmt: skip
    going = gaze.play(robot, "blue")
    await gaze.at(4.7)
    robot.say("[awed, quiet gasp] Ohhh! Look!")
    await gaze.at(11.2)
    robot.say("[whispers, dreamy] I wish...")
    await going
