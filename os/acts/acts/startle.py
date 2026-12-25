# Louis Lumière, Le Jardinier, 1895 (public domain), 17.75–20.25 s.
# https://commons.wikimedia.org/wiki/File:Le_Jardinier_%28l%27Arroseur_arros%C3%A9%29_%281895%29.webm
# The head flies back and tilts away at once. The feet catch up last.
import random

from pai_act.flow import Flow, burst, fill, glow


async def startle(robot, size=1.0, speed=1.0):
    """Springs up and back in surprise, freezes wide-eyed, then peers down at what startled it."""
    side = random.choice((-1, 1))
    high = {"shoulder": -11, "elbow": 16, "nod": 12, "tilt": -15 * side, "turn": 10 * side}
    held = dict(high, shoulder=-9, elbow=14, nod=5, tilt=-9 * side)
    look = {"shoulder": 13, "elbow": -7, "nod": -5, "tilt": 14 * side, "turn": -11 * side}

    # The 0.82 s beat of the nod. Up within the first beat, nearly two to believe it.
    await Flow(
        body=[
            (0.6, high),
            (0.99, held),
            (2.75, held),
            (3.85, look),
            (4.4, dict(look, nod=-9, tilt=17 * side)),
            (5.65, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.12, burst("white", 1.3, low=0.75, start=16), 0.16),
            (0.95, glow((1, 0.76, 0.38), 0.82), 0.7),
            (2.75, fill("warm", 1.1, level=0.85, back=0.18, down=True), 0.35),
            (4.15, glow("warm", 0.4), 1.5),
        ],
        beat=random.uniform(0.80, 0.84) / speed,
        size=size * random.uniform(0.94, 1.0),
        follow=0.36,
    ).play(robot, "white")
