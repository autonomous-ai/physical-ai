# Learned from: https://commons.wikimedia.org/wiki/File:White_Dome_Geyser_erupting.webm
# Seconds 3.75–10.75, by James St. John, CC BY 2.0 (https://creativecommons.org/licenses/by/2.0/).
# Half-second beats. The spray thins at 2, a spurt at 3–5, the second jet
# overtakes it at 8–9. Follow the falling spray back to the pool.
import random

from pai_act.flow import CHIN_UP, COIL, Flow, glow, over, run


async def fountain(robot, size=1.0, speed=1.0):
    """A blue fountain sends up a little jet, then a great plume. Bright drops fall back in two steps."""
    side = random.choice((-1, 1))

    def drops(t, pixel, falling=False):
        # Two trails race from the pool to the top. Reverse on the way down.
        height = abs(16 - pixel)
        distance = 16 - height if falling else height
        tip = 16 * ((t / 1.55 + 0.15 * side * (pixel < 16)) % 1)
        bead = max(0, 1 - abs(distance - tip) / 5)
        return (0, 0.24 + 0.76 * bead, 1)

    plume = CHIN_UP | {"turn": 8 * side, "tilt": -13 * side}
    pool = COIL | {"nod": -6, "turn": 0, "tilt": 0}
    water = Flow(
        body=[
            (1.6, {"shoulder": -19, "elbow": -21, "nod": -6}),
            (3.8, {"shoulder": 9, "elbow": 17, "nod": 11, "turn": 9 * side, "tilt": -12 * side}),
            (5.7, {"shoulder": -9, "elbow": -11, "turn": -9 * side, "tilt": 10 * side, "nod": -4}),
            (6.2, {"nod": -4}), (8.6, plume), (9.2, plume),
            (10.8, {"shoulder": -3, "elbow": 2, "tilt": 8 * side, "nod": -3}),
            (11.2, {"nod": -3}), (12.9, pool), (14.8, {}),
        ],
        light=[
            (0, drops), (3.4, glow("cyan"), 0.5), (4, drops, 1),
            (6.2, over(drops, run("cyan", 1.2, width=13, way=side)), 0.7),
            (8.1, glow("cyan"), 0.7), (9.1, lambda t, p: drops(t, p, falling=True), 0.4), (13, glow("blue", 0.46), 2),
        ],
        beat=random.uniform(0.46, 0.475) / speed, size=size * random.uniform(0.94, 1),
    )
    going = water.play(robot, "blue")
    await water.at(3.9)
    robot.say("[bubbling, playful] Shplish!")
    await water.at(8.8)
    if side > 0:
        robot.say("[big splash, delighted] Shplaaaash!")
    else:
        robot.say("[water spraying, airy] Fwoooosh!")
    await water.at(10.9)
    robot.say("[soft water drops] Plip, plip.")
    await going
