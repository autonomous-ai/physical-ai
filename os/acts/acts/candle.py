import math
import random

from pai_act.flow import LEAN, TALL, Flow, burst, glow


async def candle(robot, size=1.0, speed=1.0):
    """A match sparks, a golden flame sways, then one puff blows it out. A tiny ember returns in the dark."""
    side = random.choice((-1, 1))
    flutter = random.uniform(0.92, 1.08)

    def flame(t, pixel):
        tip = 5 * side * math.sin(math.pi * t / 1.8)
        hot = (1 + math.cos((pixel - tip) * math.pi / 16)) / 2
        flare = 0.86 + 0.09 * math.sin(5 * t) + 0.05 * math.sin(8 * t * flutter)
        return (flare, flare * (0.16 + 0.59 * hot), flare * 0.06 * hot)

    def ember(t, pixel):
        return (0.85, 0.13, 0) if 13 <= pixel <= 15 else (0, 0, 0)

    wick = Flow(
        body=[
            (1.4, {"turn": -13 * side, "tilt": -6 * side, "shoulder": -8, "elbow": -10, "nod": -5}),
            (2.4, {"turn": 6 * side, "tilt": 12 * side, "shoulder": 4, "elbow": 6, "nod": 3}),
            (4.1, TALL | {"tilt": 16 * side}),
            (5.9, {"turn": -10 * side, "tilt": -19 * side, "elbow": 21, "shoulder": 12}),
            (7.7, TALL | {"turn": 9 * side, "tilt": 16 * side}),
            (9, {"turn": 0, "tilt": 0, "nod": 9}), (9.5, {"nod": 9}),
            (11.4, LEAN), (12.2, LEAN),
            (13.7, {"shoulder": 8, "elbow": -12, "nod": -5, "tilt": 7 * side}),
            (15.8, {}),
        ],
        light=[
            (0, glow("off")), (2, burst("yellow", 1.1, start=16), 0.25),
            (2.35, flame, 0.8), (11.05, glow("off"), 0.3),
            (14.2, ember, 1.4),
        ],
        beat=random.uniform(0.45, 0.475) / speed, size=size * random.uniform(0.94, 1),
    )
    going = wick.play(robot, "warm")
    await wick.at(2.3)
    if side > 0:
        robot.say("[soft, striking a match] Fssst.")
    else:
        robot.say("[whispers, a match striking] Tsssh.")
    await wick.at(11.4)
    robot.say("[blows softly] Fffff...")
    await going
