# Louis Lumière, Le Jardinier, 1895 (public domain), 17.75–20.25 s.
# https://commons.wikimedia.org/wiki/File:Le_Jardinier_%28l%27Arroseur_arros%C3%A9%29_%281895%29.webm
# The head flies up and tilts away at once. Nothing moves until he believes it.
import random

from pai_act.flow import Flow, burst, glow


async def startle(robot, size=1.0, speed=1.0):
    """Jerks up tall with a white flash, freezes with its head askew, then sinks back slowly: startled."""
    side = random.choice((-1, 1))
    high = {"shoulder": -5, "elbow": 18, "nod": 9, "turn": 9 * side, "tilt": -24 * side}
    # A shiver in the freeze. It stays on one side: a swing to the other would be a wave.
    shiver = high | {"tilt": -20 * side, "elbow": 17}

    # The 0.82 s beat of the nod. Up within the first beat, two to believe it.
    await Flow(
        body=[
            (0.6, high),
            (0.85, shiver),
            (1.1, high),
            (2.7, high),
            (3.9, {"shoulder": -8, "elbow": 6, "nod": -7, "turn": 4 * side, "tilt": -10 * side}),
            (5.4, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.12, burst("white", 1.3, low=0.75, start=16), 0.16),
            (0.95, glow((0.8, 0.92, 1), 0.7), 0.5),
            (2.7, glow("white", 0.4), 2.6),  # a surprised light follows, which is white
        ],
        beat=random.uniform(0.80, 0.84) / speed,
        size=size * random.uniform(0.94, 1.0),
        follow=0.36,
    ).play(robot, "white")
