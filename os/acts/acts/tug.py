import math
import random

from pai_act.flow import Flow, burst, glow


def rope(beat, pixel):
    # A twisted strand pays out between pulls, then slips loose.
    pull = math.cos(math.tau * beat / 4)
    twist = 0.5 + 0.5 * math.cos(math.tau * (pixel / 8 - pull))
    return twist, (0.46 + 0.24 * pull) * twist, 0.04


async def tug(robot, size=1.0, speed=1.0):
    """Reaches for a rope, hauls twice and rocks back as the golden strand slips free."""
    side = random.choice((-1, 1))
    grab = {"turn": 11 * side, "tilt": -10 * side, "shoulder": 12, "elbow": -12, "nod": 10}
    taut = {"turn": 10 * side, "tilt": -6 * side, "shoulder": 13, "elbow": -14, "nod": 9}
    pull = Flow(
        body=[
            (2, grab),
            (4, {"turn": -11 * side, "tilt": 14 * side, "shoulder": -10, "elbow": 8, "nod": -9}),
            (6, taut),
            (6.6, taut),
            (8.6, {"turn": -16 * side, "tilt": 22 * side, "shoulder": -12, "elbow": 19, "nod": -12}),
            (10.5, {"turn": 6 * side, "tilt": -11 * side, "shoulder": 6, "elbow": -2, "nod": 7}),
            (12, {"turn": -2 * side, "tilt": 4 * side, "shoulder": -3, "elbow": 5, "nod": -2}),
            (14, {}),
        ],
        light=[
            (0, glow("off")), (0.1, rope, 1.4),
            (8.4, burst("yellow", 2.4, start=16), 0.2), (10, glow("warm", 0.3)), (12, glow("off"), 2),
        ],
        beat=random.uniform(0.46, 0.5) / speed, size=size * random.uniform(0.94, 1.03),
    )
    move = pull.play(robot, "orange")
    await pull.at(2.2)
    robot.say(random.choice(("[strained] Heave...", "[grunts] Hup!")))
    await pull.at(6.9)
    robot.say("[effortful] Ho!")
    await move
