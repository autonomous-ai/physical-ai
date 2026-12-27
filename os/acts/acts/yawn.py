# Learned from: https://commons.wikimedia.org/wiki/File:Cat_yawning_in_slow_motion.webm
# Seconds 5–13, Grendelkhan, CC BY-SA 4.0. The chin rises first. The mouth closes before the head comes down.
import random

from pai_act.flow import CHIN_UP, COIL, Flow, fill, glow

NEEDS = ("body", "light", "voice")
VOICE = "yawning, sleepy"


async def yawn(robot, size=1.0, speed=1.0):
    """Droops, stretches up in a wide golden yawn, then sinks with a sleepy shake of the head."""
    side = random.choice((-1, 1))
    low = COIL | {"nod": -15, "turn": -9 * side, "tilt": 11 * side}
    stretch = CHIN_UP | {"shoulder": 1, "turn": 7 * side, "tilt": -6 * side}
    gold = (1, 0.56, 0.14)
    await Flow(
        body=[
            (2.2, low),
            (2.7, low),
            (4.2, {"nod": 12, "shoulder": -22, "elbow": -18}),
            (8.1, stretch),
            (9.5, stretch | {"turn": 2 * side, "tilt": -3 * side}),
            (10.8, stretch),
            (11.9, {"turn": 0, "tilt": 0, "nod": 7, "elbow": 27}),
            (14.2, {"shoulder": -12, "elbow": -13, "nod": -16, "tilt": 12 * side}),
            (15.1, {"tilt": -9 * side, "turn": 5 * side}),
            (16, {}),
        ],
        light=[
            (0, glow("warm", 0.31)),
            (1, glow("warm", 0.1), 1.3),
            (2.7, fill(gold, 5.5, level=1, back=0.1), 0.5),
            (11, fill(gold, 1.4, level=1, back=0.18, down=True), 0.3),
            (13.5, glow("warm", 0.32), 2.5),
        ],
        beat=random.uniform(0.46, 0.48) / speed,
        size=size * random.uniform(0.95, 1.04),
    ).play(robot, "warm")
