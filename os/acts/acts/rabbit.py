import math
import random

from pai_act.flow import Flow, breathe, burst, glow, over


def ears(beat, pixel):
    """Two tips of light spread apart above a twitching pink nose."""
    angle = math.tau * min(pixel, 32 - pixel) / 32
    tips = max(0, math.cos(angle - 0.45 - 0.14 * min(beat, 3))) ** 24
    nose = max(0, -math.cos(angle)) ** 12 * (0.65 + 0.35 * math.cos(beat * math.tau))
    return tips + nose, 0.72 * tips + 0.1 * nose, 0.85 * tips + 0.35 * nose


async def rabbit(robot, size=1.0, speed=1.0):
    """Bounds twice in white, sniffs the ground, then sits up with two bright ears."""
    side = random.choice((-1, 1))
    crouch = {"shoulder": -14, "elbow": -17, "nod": 1, "turn": 5 * side, "tilt": -4 * side}
    hop = {"shoulder": 10, "elbow": 11, "nod": 4, "turn": 10 * side, "tilt": 6 * side}
    hops = Flow(
        body=[
            (1.2, crouch), (1.8, crouch),
            (3.3, hop), (4.8, crouch), (5.5, crouch),
            (7.2, hop | {"elbow": 16, "turn": 15 * side}), (8.8, crouch | {"turn": 14 * side}),
            (9.3, {"nod": -5}), (9.8, {"nod": 1}), (10.3, {"nod": -5}), (10.8, {"nod": 1}),
            (13, {"turn": -4 * side, "tilt": 9 * side, "shoulder": -2, "elbow": 24, "nod": 9}),
            (13.7, {"tilt": 4 * side}), (15.5, {}),
        ],
        light=[
            (0, breathe("warm", 0.15, 0.65, 4)),
            (2.7, burst("white", 2, low=0.38, start=16), 0.4),
            (5.8, over(burst("white", 1.5, start=16), breathe("warm", 0.4, 0.95)), 0.4),
            (8, over(ears, glow("white", 0.25)), 0.8),
            (13.7, glow("warm", 0.35), 2),
        ],
        beat=random.uniform(0.46, 0.485) / speed, size=size * random.uniform(0.93, 1.04),
    )
    move = hops.play(robot, "white")
    await hops.at(2.6)
    if move.done():
        return
    robot.say(random.choice(("[playful] Hippity hop!", "[giggles] Hop, hop!")))
    await hops.at(9)
    if move.done():
        return
    robot.say("[sniffs] Sniff, sniff.")
    await move
