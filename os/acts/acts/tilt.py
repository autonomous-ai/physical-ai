# Learned from: https://commons.wikimedia.org/wiki/File:Barn_owl_and_little_owl_in_a_pet_shop.webm
# Hungarian Snow, CC BY-SA 2.0, 11.48–13.73 s. The barn owl on the left.
import math
import random

from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


async def tilt(robot, size=1.0, speed=1.0):
    """Tips its head to one side, coming down a little, and holds it: listening, or not quite sure."""
    side = random.choice((-1, 1))
    # The base turns a little against the tilt, so the face stays with the person.
    cocked = {"turn": 10 * side, "shoulder": 14, "elbow": -3, "nod": 8, "tilt": -24 * side}

    # A brow of light on the side that is up.
    def brow(beat, pixel):
        progress = min(1, beat / 2, (7 - beat) / 2)
        arc = (1 - math.cos(math.pi * progress)) / 2
        angle = math.tau * pixel / 32 - side * arc
        light = 0.1 + 0.9 * max(0, math.cos(angle))
        return light, 0.75 * light, 0.32 * light

    # A little lift, then the owl's quick turn. Let the face settle and wait.
    # Shorten the reach at fast tempos so the motors still have time to hold.
    beat = max(0.21, min(0.32, 0.29 / math.sqrt(speed)))
    await Flow(
        body=[
            (0.5, {"turn": -2 * side, "elbow": 3, "nod": 3}),
            (2.3, cocked),
            (5, cocked),
            (7, {}),
        ],
        light=[
            (0, glow("warm", 0.32)),
            (0.3, brow, 0.7),
            (5, glow("warm", 0.32), 2),
        ],
        beat=beat, size=min(size, beat / 0.24),
    ).play(robot)
