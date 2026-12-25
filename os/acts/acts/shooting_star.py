import math
import random

from pai_act.flow import PIXELS, Flow, over, twinkle


def night(beat, i):
    return (0.0, 0.015, 0.09)


async def shooting_star(robot, size=1.0, speed=1.0):
    """Gazes up at a sky of slow stars. One falls: its head follows it all the way across, and it closes its light to make a wish."""
    side = random.choice((-1, 1))
    sky = {"shoulder": 10, "elbow": 26, "nod": 17}
    stars = over(night, twinkle("white", low=0.0, high=0.55, beats=5, share=0.22))

    def star(beat, i):
        """A white head and a long blue tail, once from the top round to the bottom."""
        at = (beat / 2.6) * (PIXELS / 2 + 3)
        behind = at - (i if side > 0 else (PIXELS - i) % PIXELS)
        k = max(0.0, 1 - behind / 9) if 0 <= behind < 9 else 0.0
        return (k**3, 0.25 * k + 0.7 * k**3, 0.9 * k)

    def wish(beat, i):
        k = 0.12 + 0.55 * (1 - math.cos(2 * math.pi * min(1.0, beat / 5))) / 2
        return (1.0 * k, 0.72 * k, 0.25 * k)

    gaze = Flow(
        body=[
            (2.6, sky | {"turn": -16 * side, "tilt": -10 * side}), (5, sky | {"turn": -18 * side, "tilt": -12 * side}),
            (8.4, {"shoulder": 14, "elbow": -6, "nod": -4, "turn": 20 * side, "tilt": 18 * side}), (9.4, {"shoulder": 14, "elbow": -6, "nod": -4, "turn": 20 * side, "tilt": 18 * side}),
            (11.6, {"shoulder": -4, "elbow": -16, "nod": -12, "turn": 0, "tilt": 0}), (13.8, {"shoulder": -4, "elbow": -16, "nod": -12, "turn": 0, "tilt": 0}),
            (16, sky | {"nod": 12, "shoulder": 4, "elbow": 12}), (17, sky | {"nod": 12, "shoulder": 4, "elbow": 12}),
            (19, {}),
        ],
        light=[(0, stars, 1), (5.2, over(stars, star), 0.2), (9.2, night, 1), (11.8, wish, 1), (16.6, stars, 1.6)],
        beat=0.42 / speed,
        size=size,
    )  # fmt: skip
    going = gaze.play(robot, "blue")
    await gaze.at(5.4)
    robot.say("[awed, quiet gasp] Ohhh! Look!")
    await gaze.at(11.8)
    robot.say("[whispers, dreamy] I wish...")
    await going
