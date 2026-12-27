# Learned from: Steamboat Willie (1928), the eight seconds at the wheel before the whistles.
# Public domain in the US. Two throws of the hands 64 film frames apart, then the long reach and tug.
import math
import random

from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


async def dance_whistle_bounce(robot, size=1.0, speed=1.0):
    """A sailor's dance at the wheel in broad, even swings, then reaches up and pulls a whistle cord in a puff of white steam."""
    side = random.choice((-1, 1))

    def wheel(beat, pixel):
        # The spoke goes with the base. The opposite spoke lights up on each kick.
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
        # One full white puff on the downstroke, breaking into three plumes as it clears.
        jet = (0.5 + 0.5 * math.cos(3 * math.pi * pixel / 16)) ** 3
        white = math.exp(-((beat - 0.85) / (0.55 + 0.85 * jet)) ** 2)
        return 0.16 + 0.84 * white, 0.25 + 0.75 * white, 0.45 + 0.55 * white

    # Three beats between sides. The arm swings under the wheel, then lifts through the middle.
    low = {"turn": 20 * side, "shoulder": -11, "elbow": -10, "nod": -9, "dip": 1.5}
    back = low | {"turn": -20 * side}
    kick = {"turn": 0, "shoulder": 11, "elbow": 12, "nod": 12}
    high = {"turn": -15 * side, "shoulder": 13, "elbow": 19, "nod": 17, "dip": 0}
    await Flow(
        body=[
            (1.5, low),
            (3, kick),
            (4.5, back),
            (6, kick | {"shoulder": 7, "elbow": 10, "nod": 7}),
            (7.5, low),
            (9, kick | {"elbow": 14, "nod": 15}),
            (10.5, back),
            (12, kick | {"shoulder": 6, "elbow": 9, "nod": 7}),
            (13.5, low),
            (15.8, high),
            # Up on its toes for the cord, and straight into the tug.
            (16.6, high | {"elbow": 24, "shoulder": 15}),
            (18.4, {"turn": 8 * side, "shoulder": -15, "elbow": -11, "nod": -15}),
            (20.6, {}),
        ],
        light=[
            (0, wheel),
            (13.5, glow("warm"), 2.3),
            (16.7, steam, 0.45),
            (18.4, glow("warm", 0.35), 2.2),
        ],
        # Keep the slowest request inside fifteen seconds and the fastest above eight.
        beat=(4 / 9) / max(2 / 3, min(1.2, speed)),
        size=min(size, 1.2),
    ).play(robot, "cyan")
