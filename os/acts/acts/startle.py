# The freeze is learned from: Louis Lumière, Le Jardinier, 1895 (public domain), 17.75–20.25 s.
# https://commons.wikimedia.org/wiki/File:Le_Jardinier_%28l%27Arroseur_arros%C3%A9%29_%281895%29.webm
# The head flies up and tilts away at once. Then nothing moves until he believes it. The duck and the two peeks are drawn
# by eye: with the jump alone, viewers of a real lamp saw it perk up.
import random

from pai_act.flow import Flow, burst, glow


async def startle(robot, size=1.0, speed=1.0):
    """Jumps with a white flash, ducks at once and freezes there, then peeks to both sides for what that was: startled."""
    side = random.choice((-1, 1))
    jump = {"shoulder": -4, "elbow": 13, "nod": 13, "turn": 8 * side, "tilt": -12 * side}
    duck = {"shoulder": -18, "elbow": -16, "nod": -14, "turn": 9 * side, "tilt": -12 * side}
    # A shiver in the freeze. It stays on one side: a swing to the other would be a wave.
    shiver = [
        (1.47 + 0.17 * i, duck | {"turn": (9 + way) * side, "tilt": (way - 12) * side})
        for i, way in enumerate((3, -3) * 4)
    ]
    peek = {"shoulder": -14, "elbow": -4, "nod": 6, "tilt": 0}
    here, there = peek | {"turn": -13 * side}, peek | {"turn": 13 * side}

    await Flow(
        body=[
            (0.4, jump),
            (0.5, jump),
            (1.3, duck),
            *shiver,
            (3.0, duck),
            (3.7, here),
            (4.2, here),
            (4.95, there),
            (5.4, there),
            (6.2, {"shoulder": -5, "elbow": 5, "nod": 5, "turn": 0}),
            (7.4, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.05, burst("white", 0.7, low=0.8, start=16), 0.1),
            (0.9, glow((0.8, 0.92, 1), 0.4), 0.3),
            (5.6, glow("warm", 0.4), 1.5),
        ],
        beat=1 / speed,
        size=size,
        follow=0.0,
    ).play(robot, "white")
