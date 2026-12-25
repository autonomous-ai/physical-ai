# Learned from: https://commons.wikimedia.org/wiki/File:Desert_Cottontail_locomotion.webm, seconds 1 to 4.5, by David Starner, CC BY-SA 3.0
# At eight frames a second: gather, long bound at 8, tuck at 13, ears turn first,
# spring the other way at 17, sit at 22. Stretch the clock for the little arm.
import math
import random

from pai_act.flow import COIL, TALL, Flow, burst, glow, over


def muzzle(beat, pixel):
    """White ears on top, pink nose underneath. Only the nose twitches."""
    angle = math.tau * min(pixel, 32 - pixel) / 32
    ears = max(0, math.cos(angle - 0.68)) ** 16
    nose = max(0, -math.cos(angle)) ** 5 * (0.6 + 0.4 * math.cos(beat * math.pi))
    return ears + nose, 0.9 * ears + 0.08 * nose, 0.95 * ears + 0.4 * nose


async def rabbit(robot, size=1.0, speed=1.0):
    """Crouches, bounds one way and springs back, then twitches a pink nose between two white ears."""
    side = random.choice((-1, 1))
    tucked = COIL | {"turn": 19 * side, "tilt": -9 * side}
    fur = over(muzzle, glow("pink", 0.4))
    jump = over(burst("white", 3, start=16), glow("pink", 0.42))
    sniff = min(5, 5 / size)
    hops = Flow(
        body=[
            (2.6, COIL | {"turn": -18 * side, "tilt": 8 * side}),
            (7.6, TALL | {"turn": 6 * side, "tilt": -14 * side, "nod": 9}),
            (12.6, tucked), (13.1, tucked | {"tilt": -3 * side}),
            (17.7, TALL | {"turn": -4 * side, "tilt": 17 * side, "elbow": 24, "nod": 6}),
            (22.3, COIL | {"turn": -19 * side, "tilt": -6 * side}),
            (23, {"nod": -sniff}), (24, {"nod": sniff / 2}),
            (25, {"nod": -sniff}), (26, {"nod": sniff / 2}),
            (29, {}),
        ],
        light=[
            (0, fur), (6, jump, 1), (9, fur, 2),
            (16, jump, 1), (19, muzzle, 2),
            (26, glow("warm", 0.35), 3),
        ],
        beat=random.uniform(0.263, 0.268) / speed, size=size * random.uniform(0.92, 0.95),
    )
    move = hops.play(robot, "pink")
    await hops.at(7)
    robot.say(random.choice(("[playful] Hop!", "[giggles] Boing!")))
    await hops.at(17)
    robot.say("[playful] Hop!")
    await hops.at(22)
    robot.say("[sniffs] Sniff, sniff.")
    await move
