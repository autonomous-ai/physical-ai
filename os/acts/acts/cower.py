# Learned from: https://commons.wikimedia.org/wiki/File:Hermit_crab_coming_out_of_its_shell.webm
# 7.875–13.875 s, Mary Qin, CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/).
# Half-second beats. Fold behind the claw, feelers trembling. A look out at 4,
# then retreat even further. The last feeler to disappear is a low arc of light.
import math
import random

from pai_act.flow import CURL, Flow, glow


async def cower(robot, size=1.0, speed=1.0):
    """Makes all of itself small at once, shivers, peeks back and shrinks smaller still: very scared."""
    side = random.choice((-1, 1))
    tucked = {"shoulder": -8, "elbow": -24, "nod": -15, "turn": 16 * side}
    deeper = CURL | {"turn": 20 * side}

    # The light trembles along the lower lip in time with the head.
    def tremble(beat, pixel):
        centre = 16 + side * 2 * math.sin(2 * math.pi * beat)
        edge = max(0, 1 - abs(pixel - centre) / 6)
        return (0.18 * edge, 0.13 + 0.7 * edge, 0.36 + 0.64 * edge)

    fright = Flow(
        body=[
            (1.2, tucked), (1.6, tucked),
            (1.92, {"turn": 10 * side, "nod": -12, "elbow": -22}), (2.26, {"turn": 17 * side, "nod": -16, "elbow": -26}),
            (2.58, {"turn": 11 * side, "nod": -13, "elbow": -23}), (2.9, tucked),
            (3.4, tucked), (4.3, {"turn": -5 * side, "nod": -9, "elbow": -21}),
            (4.7, {"nod": -9}), (5.7, tucked), (6.1, tucked), (7.4, deeper),
            (7.74, {"turn": 14 * side, "nod": -13, "elbow": -26}), (8.08, deeper), (8.38, {"turn": 16 * side, "nod": -14, "elbow": -28}),
            (8.68, deeper), (10, deeper),
            (11, {"shoulder": -5, "elbow": -10, "turn": 2 * side, "nod": -13}),
            (12, {}),
        ],
        light=[
            (0, glow("warm", 0.35)), (0.1, glow("yellow"), 0.2), (0.35, tremble, 0.85),
            (3.55, glow("cyan", 0.58), 0.85), (4.8, tremble, 0.8), (6.15, glow("yellow"), 0.3),
            (6.55, tremble, 0.8), (8.7, glow("blue", 0.16), 1), (10, glow("warm", 0.32), 2),
        ],
        beat=random.uniform(0.49, 0.5) / speed, size=size, follow=0.45,
    )
    await fright.play(robot, "blue")
