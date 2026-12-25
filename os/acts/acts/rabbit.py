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
    """Bounds twice in pink, sniffs the ground, then sits up with two bright ears."""
    side = random.choice((-1, 1))
    crouch = {"shoulder": 6, "elbow": -15, "nod": 10, "turn": 5 * side, "tilt": -4 * side}
    hop = {"shoulder": -8, "elbow": 10, "nod": 3, "turn": 10 * side, "tilt": 6 * side}
    hops = Flow(
        body=[
            (1.5, crouch), (2, crouch),
            (3.5, hop), (5, crouch | {"turn": 11 * side}),
            (6.7, hop | {"elbow": 16, "turn": 15 * side}), (8.4, crouch | {"turn": 14 * side}),
            (9, {"nod": 2}), (9.6, {"nod": 10}), (10.2, {"nod": 2}),
            (12.5, {"turn": -4 * side, "tilt": 9 * side, "shoulder": -2, "elbow": 24, "nod": 9}),
            (13.3, {"tilt": 4 * side}), (15.5, {}),
        ],
        light=[
            (0, breathe("pink", 0.15, 0.65, 4)),
            (2.7, burst("pink", 2, low=0.38, start=16), 0.4),
            (5.8, over(burst("white", 1.5, start=16), breathe("pink", 0.4, 0.95)), 0.4),
            (8, over(ears, glow("pink", 0.25)), 0.8),
            (13.3, glow("warm", 0.35), 2),
        ],
        beat=random.uniform(0.46, 0.485) / speed, size=size * random.uniform(0.93, 1.04),
    )
    move = hops.play(robot, "pink")
    await hops.at(2)
    robot.say(random.choice(("[playful] Hippity hop!", "[giggles] Hop, hop!")))
    await hops.at(8.4)
    robot.say("[sniffs] Sniff, sniff.")
    await move
