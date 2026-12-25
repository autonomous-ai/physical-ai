import math
import random

from pai_act.flow import Flow, burst, fill, glow, over


async def fish(robot, size=1.0, speed=1.0):
    """Swims in two blue arcs, noses up through a trail of bubbles, then flicks its tail and dives."""
    side = random.choice((-1, 1))

    def bubbles(t, pixel):
        # Two streams travel from the bottom of the ring to the surface, out of step.
        height = abs(16 - pixel)
        rise = (t / 2.3 + (0.5 if pixel < 16 else 0)) % 1
        foam = max(0, 1 - abs(height - (20 * rise - 2)) / 2.5)
        water = 0.5 + 0.2 * math.sin(math.pi * (t / 2 + side * pixel / 16))
        return (foam * 0.8, water * 0.55 + foam * 0.65, water + foam * 0.4)

    surface = {"turn": 8 * side, "tilt": -11 * side, "shoulder": 9, "elbow": 17, "nod": 6}
    swim = Flow(
        body=[
            (1.9, {"turn": -13 * side, "tilt": 15 * side, "shoulder": 5, "elbow": -16, "nod": -5}),
            (3.4, {"turn": -4 * side, "tilt": 17 * side, "shoulder": 6, "elbow": 0, "nod": 8}),
            (4.8, {"turn": 15 * side, "tilt": -8 * side, "shoulder": 9, "elbow": 17, "nod": 1}),
            (6.6, {"turn": -7 * side, "tilt": -15 * side, "shoulder": 5, "elbow": -14, "nod": -7}),
            (7.8, {"turn": -16 * side, "tilt": 9 * side, "shoulder": 7, "elbow": -3, "nod": 9}),
            (9.4, surface), (10, surface),
            (11.2, {"turn": 17 * side, "tilt": -19 * side, "shoulder": 15, "elbow": 30, "nod": 14}),
            (13.6, {"turn": -12 * side, "tilt": 10 * side, "shoulder": 5, "elbow": -12, "nod": -10}),
            (15.6, {}),
        ],
        light=[
            (0, fill("blue", 1.8)), (1, bubbles, 1.4),
            (9.2, glow("cyan", 0.22), 0.8), (10.3, over(bubbles, burst("white", 1.7)), 0.3),
            (11.7, fill("blue", 2.2, down=True), 1), (13.7, glow("warm", 0.35), 2),
        ],
        beat=random.uniform(0.44, 0.48) / speed, size=size * random.uniform(0.93, 1),
    )
    going = swim.play(robot, "blue")
    await swim.at(1.7)
    if side > 0:
        robot.say("[bubbly, playful] Blub blub.")
    else:
        robot.say("[soft, playful] Glug, glug.")
    await swim.at(10.5)
    if side > 0:
        robot.say("[high, playful] Bloop!")
    else:
        robot.say("[playful] Plop!")
    await going
