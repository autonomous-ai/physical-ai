# Learned from: https://commons.wikimedia.org/wiki/File:Black_cat_begging_the_food_movement_-_20260928_105002.webm
# Seconds 91–98, by 매일 누군가가 도둑맞을 때마다, CC0 1.0.
# Half-second beats. The paws stay planted. Two little checks down, then the nose
# leads a long look away (beat 9), holds there until 11 and drops back to the paws.
import random

from pai_act.flow import COIL, TALL, Flow, burst, glow, run


async def impatient(robot, size=1.0, speed=1.0):
    """Checks the time with three sharp taps, looks away in red and slumps with a long impatient sigh."""
    side = random.choice((-1, 1))
    watch = {"turn": 13 * side, "tilt": -10 * side, "shoulder": 6, "elbow": 7, "nod": 8}
    tap = {"nod": -10, "tilt": -2 * side, "elbow": -6}
    taps = (1.9, 3.9, 5.5)
    away = TALL | {"nod": 7, "turn": -19 * side, "tilt": 14 * side}
    waiting = Flow(
        body=[
            (0.8, watch), (1.7, tap), (2.7, watch), (3.7, tap), (4.5, watch), (5.3, tap),
            (6.3, watch | {"turn": 0, "tilt": 9 * side}), (7.7, {"turn": -19 * side, "tilt": 14 * side, "elbow": 14}),
            (8.9, away), (10.1, away),
            (12.8, COIL | {"nod": -17, "turn": 6 * side, "tilt": -7 * side}),
            (14.6, {}),
        ],
        light=[
            (0, run("yellow", 2, width=7)),
            *[(at - 0.3, burst("orange", 1.1, start=16), 0.2) for at in taps],
            (6.2, run("orange", 1.6, way=-side), 0.5),
            (7.6, glow("red"), 1.4), (10.2, glow("warm", 0.09), 2.8),
            (13, glow("warm", 0.4), 1.8),
        ],
        beat=random.uniform(0.47, 0.49) / speed, size=size * random.uniform(0.94, 1),
    )
    going = waiting.play(robot, "orange")
    await waiting.at(taps[0])
    robot.say("[impatient, clipped] Tch.")
    await waiting.at(taps[1])
    robot.say("[impatient, quickening] Tch, tch!")
    await waiting.at(10.2)
    if side > 0:
        robot.say("[long exasperated sigh] Haaaah.")
    else:
        robot.say("[frustrated, long sigh] Huuufff.")
    await going
