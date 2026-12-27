# Learned from: https://commons.wikimedia.org/wiki/File:Hermit_crab_coming_out_of_its_shell.webm
# 7.875–13.875 s, Mary Qin, CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/).
# Half-second beats. Fold behind the claw. Only the feelers stir, in two short
# flurries. The face is the last thing to come out from under cover.
import random

from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


async def cower(robot, size=1.0, speed=1.0):
    """Folds low and away, trembles under a pale light and creeps back out, still scared."""
    side = random.choice((-1, 1))
    shell = {"shoulder": -4, "elbow": -30, "nod": -17, "turn": 21 * side}
    quiver = shell | {"turn": 13 * side, "nod": -11, "elbow": -27}
    faint = shell | {"turn": 15 * side, "nod": -13, "elbow": -28}
    ice = (0.44, 0.79, 1)

    await Flow(
        body=[
            (1.45, shell), (2.2, shell),
            (2.55, quiver), (2.9, shell), (3.25, faint), (3.6, shell),
            (5.35, shell), (5.7, quiver), (6.05, shell), (6.4, faint), (6.75, shell),
            (7.6, shell),
            # Unwind from the foot. The chin stays tucked while the arm uncurls.
            (9.1, {"turn": 8 * side, "elbow": -24, "shoulder": -14}),
            (10.4, {"turn": -3 * side, "elbow": -12, "shoulder": -9, "nod": -12}),
            (11.8, {}),
        ],
        light=[(0, glow(ice, 0.83)), (0.1, glow(ice, 0.32), 1.4), (7.7, glow(ice, 0.62), 4)],
        beat=random.uniform(0.49, 0.5) / speed, size=size, follow=0.55,
    ).play(robot, "cyan")
