import math
import random

from pai_act.flow import Flow, glow


async def candle(robot, size=1.0, speed=1.0):
    """A candle flickers upright, gutters in a breeze and settles back into a steady golden flame."""
    side = random.choice((-1, 1))
    flutter = random.uniform(0.92, 1.08)

    def flame(t, pixel):
        # The flame grows from the base of the ring. Its bright tip moves with the shade.
        height = (1 + math.cos(pixel * math.pi / 16)) / 2
        wind = math.exp(-((t - 8.4) / 1.6) ** 2)
        still = min(1, max(0, (13 - t) / 2))
        flicker = (0.09 * math.sin(4 * t) + 0.05 * math.sin(7 * t * flutter)) * still
        reach = min(1, t / 3) * (1.13 + flicker - 0.99 * wind)
        bent = side * math.sin(pixel * math.pi / 16) * wind
        hot = min(1, max(0, (reach - height + 0.17 * bent) * 4))
        return (0.09 + 0.91 * hot, hot * (0.7 - 0.49 * height + flicker), hot * 0.055)

    upright = {"shoulder": 18, "elbow": 26, "nod": -4, "turn": 0, "tilt": 0}
    gutter = {"shoulder": 11, "elbow": 15, "nod": -4, "turn": 7 * side, "tilt": 14 * side}
    wick = Flow(
        body=[
            (1, {"elbow": 3, "nod": -2}),
            (3.4, upright), (4.3, {"turn": 3 * side, "tilt": -5 * side, "elbow": 23}),
            (5.4, {"turn": -3 * side, "tilt": 5 * side, "elbow": 27}),
            (6.3, upright), (8.1, gutter), (8.7, gutter),
            (11.4, upright | {"elbow": 30, "tilt": -3 * side}),
            (12.5, upright), (13.2, upright), (16, {}),
        ],
        light=[(0, flame), (12, glow((1, 0.54, 0.06)), 1.5), (13.7, glow("warm", 0.63), 2.4)],
        beat=random.uniform(0.43, 0.47) / speed, size=size * random.uniform(0.94, 1),
    )
    going = wick.play(robot, "warm")
    await wick.at(1)
    if side > 0:
        robot.say("[soft, striking a match] Fssst.")
    else:
        robot.say("[whispers, a match striking] Tsssh.")
    await wick.at(8.4)
    robot.say("[very soft, airy] Fffff...")
    await going
