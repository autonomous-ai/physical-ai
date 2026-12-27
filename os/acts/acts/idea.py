# Stephen (Why Steve) Jacobs, Pexels licence, 2 to 6 s. An owl turning its head.
# https://www.pexels.com/video/owl-turning-head-12975309/
import random

from pai_act.flow import Flow, burst, glow


async def idea(robot, size=1.0, speed=1.0):
    """Gazes off to one side with its head askew, puzzling, then turns to you and lights up: it has an idea."""
    side = random.choice((-1, 1))
    away = {"shoulder": -6, "elbow": 12, "nod": 4, "turn": 21 * side}
    at_you = {"shoulder": 12, "elbow": 4, "nod": 6, "turn": -4 * side}
    await Flow(
        body=[
            (1.4, away),
            (4.6, away),  # not a stir
            (5.6, {"shoulder": 0, "elbow": -4, "nod": -8, "turn": 6 * side}),  # round, by way of below
            (6.8, at_you),
            (11, at_you),  # the stare
            (12.6, {}),
        ],
        light=[
            (0, glow("warm", 0.2)),
            (6.2, burst("yellow", beats=1.5, low=0.8), 0.4),
            (7.4, glow("yellow", 0.8)),
            (11, glow("warm", 0.3), 1.5),
        ],
        beat=0.5 / speed,
        size=size,
    ).play(robot)
