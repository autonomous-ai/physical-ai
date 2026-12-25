import math
import random

from pai_act.flow import Flow, breathe


def sleepy_eyes(beat, pixel):
    # Two amber crescents narrow to a slit and open again in the stretch.
    eye = math.sin(math.tau * pixel / 32) ** 8
    blink = math.exp(-((beat - 8.3) / 0.85) ** 2)
    purr = 0.5 + 0.5 * math.sin(math.pi * beat)
    amber = (0.16 + 0.14 * purr + 0.7 * eye) * (1 - blink)
    return amber, 0.48 * amber, 0.02 * amber


async def cat_wakes(robot, size=1.0, speed=1.0):
    """Uncurls with a purr, stretches low and long, blinks amber and shivers up into a sleepy meow."""
    side = random.choice((-1, 1))
    curl = {"shoulder": -27, "elbow": -30, "nod": -14, "turn": 16 * side, "tilt": 21 * side}
    stretch = {"shoulder": 16, "elbow": -24, "nod": 6, "turn": -6 * side, "tilt": -6 * side}
    cat = Flow(
        body=[
            (2.25, curl),
            (3.25, curl),
            (4.5, {"nod": -6, "tilt": 10 * side, "turn": 12 * side, "shoulder": -14}),
            (7, stretch),
            (8.45, stretch),
            (10.3, {"shoulder": 19, "elbow": 4, "nod": -10, "turn": 0, "tilt": 0, "sway": 6, "side": 0.85}),
            (12.3, {"shoulder": 16, "elbow": 26, "nod": -9, "sway": 3}),
            (13.7, {"shoulder": 7, "elbow": 18, "nod": 9, "turn": 8 * side, "tilt": -14 * side, "sway": 0}),
            (16, {}),
        ],
        light=[
            (0, sleepy_eyes),
            (9.3, breathe("warm", 0.28, 0.96, 5.8), 2.8),
        ],
        beat=random.uniform(0.45, 0.48) / speed,
        size=size,
    )
    going = cat.play(robot, "warm")
    await cat.at(1.4)
    robot.say("[purring, soft] Prrrr...")
    await cat.at(11.8)
    if random.choice((True, False)):
        robot.say("[sleepy, stretching] Mrrroooow.")
    else:
        robot.say("[sleepy, curious] Mrrrup?")
    await going
