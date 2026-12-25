import math
import random

from pai_act.flow import Flow, breathe, burst, glow, over


def muzzle(beat, pixel):
    """Two white ears and a pink dot that twitches on the double sniff."""
    angle = math.tau * min(pixel, 32 - pixel) / 32
    ears = max(0, math.cos(angle - 0.6)) ** 24
    nose = max(0, -math.cos(angle)) ** 48 * (0.6 + 0.4 * math.cos(beat * math.tau))
    return ears + nose, 0.9 * ears + 0.08 * nose, 0.8 * ears + 0.4 * nose


async def rabbit(robot, size=1.0, speed=1.0):
    """Springs twice across the desk, stops low and twitches a pink nose between white ears."""
    side = random.choice((-1, 1))
    low = {"shoulder": -21, "elbow": -22, "nod": 0, "tilt": 0}
    high = {"shoulder": 15, "elbow": 17, "nod": 6}
    start = low | {"turn": -18 * side}
    land = low | {"turn": 0}
    hops = Flow(
        body=[
            (1.6, start), (2.2, start),
            (4.7, high | {"turn": -9 * side, "tilt": 9 * side}),
            (7.2, land), (7.8, land),
            (10.5, high | {"turn": 9 * side, "tilt": -9 * side, "elbow": 21}),
            (13.2, low | {"turn": 18 * side}),
            (13.8, {"nod": -5}), (14.4, {"nod": 2}),
            (15, {"nod": -5}), (15.6, {"nod": 2}),
            (17, {"turn": 12 * side, "tilt": 7 * side, "nod": 7}),
            (19, {}),
        ],
        light=[
            (0, breathe("warm", 0.12, 0.6, 4)),
            (3.9, burst("white", 2.5, start=16), 0.6),
            (6.4, glow("orange", 0.4), 0.9),
            (9.6, over(burst("white", 3, start=16), breathe("warm", 0.3, 0.8)), 0.5),
            (12.6, muzzle, 0.6),
            (17, glow("warm", 0.35), 2),
        ],
        beat=random.uniform(0.39, 0.4) / speed, size=size * random.uniform(0.92, 1),
    )
    move = hops.play(robot, "white")
    await hops.at(4.2)
    robot.say(random.choice(("[playful] Hop!", "[giggles] Boing!")))
    await hops.at(10)
    robot.say("[playful] Hop!")
    await hops.at(13.7)
    robot.say("[sniffs] Sniff, sniff.")
    await move
