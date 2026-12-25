# Learned from: Steamboat Willie (1928), the eight seconds at the wheel before the whistles.
# Public domain in the US. Two throws of the hands, 64 film frames apart, then the long reach and tug.
import math
import random

from pai_act.flow import CHIN_UP, COIL, Flow, glow


async def dance_whistle_bounce(robot, size=1.0, speed=1.0):
    """Rocks at the wheel, kicks up twice, then reaches high and tugs a whistle cord in a puff of gold."""
    side = random.choice((-1, 1))

    def wheel(beat, pixel):
        # The rim turns with the hips. The spoke opposite the bright one catches up at each kick.
        turn = math.sin(math.pi * beat / 3)
        angle = math.pi * pixel / 16 - side * 1.9 * turn
        spoke = (0.5 + 0.5 * math.cos(angle)) ** 5
        answer = (0.5 - 0.5 * math.cos(angle)) ** 5
        heel = (0.5 + 0.5 * math.cos(math.tau * beat)) ** 2
        gold = max(spoke, answer * (0.4 + 0.6 * heel))
        kick = 0.65 * math.exp(-((beat - 3.1) / 0.5) ** 2) + math.exp(-((beat - 9.1) / 0.6) ** 2)
        gold = max(gold, kick)
        return gold, 0.2 + 0.61 * gold, 0.1 + 0.8 * (1 - gold) * (0.3 + 0.7 * heel)

    def steam(beat, pixel):
        # Three plumes above the tug, from the middle out.
        height = abs(pixel - 16) / 16
        jet = (0.5 + 0.5 * math.cos(3 * math.pi * pixel / 16)) ** 3
        white = jet * math.exp(-((beat - 1.1 + 0.6 * height) / 0.65) ** 2)
        return 1, 0.55 + 0.45 * white, white

    rock = {"sway": 13 * side, "throw": 0.7, "side": 3, "dip": 3.5}
    kick = {"shoulder": 8, "elbow": 12, "nod": 10}
    back = {"shoulder": -14, "elbow": -7, "nod": 3}
    reach = CHIN_UP | {"turn": -19 * side, "tilt": -9 * side, "sway": 0, "dip": 0}
    await Flow(
        body=[
            (0.2, {"side": 3}),
            (1.3, rock | {"shoulder": -8, "elbow": -10, "nod": -7}),
            (3, kick),
            (4.7, back),
            (6.2, kick | {"elbow": 7}),
            (7.3, {"shoulder": 2, "elbow": 1, "nod": -6}),
            (9, {"shoulder": 15, "elbow": 24, "nod": 16}),
            (11.6, back),
            (13.6, {"shoulder": 4, "elbow": 4, "nod": -9, "sway": 9 * side}),
            (15.6, reach),
            (16, reach),
            (17.5, {"shoulder": -7, "elbow": 1, "nod": -15, "turn": -5 * side, "tilt": 10 * side}),
            (19.2, COIL | {"turn": 11 * side, "tilt": -12 * side, "nod": -10}),
            (21.8, {}),
        ],
        light=[
            (0, wheel),
            (14.6, glow("warm"), 1.7),
            (16.2, glow("blue", 0.56), 1.2),
            (17.6, steam, 0.7),
            (19.5, glow("warm", 0.35), 2.3),
        ],
        # 22 beats including the head settling. Keep even a slow or quick request within 8–15 s.
        beat=(4 / 9) / max(2 / 3, min(1.2, speed)),
        size=size,
    ).play(robot, "cyan")
