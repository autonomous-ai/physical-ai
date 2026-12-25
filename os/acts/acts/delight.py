# Learned from: https://www.pexels.com/video/a-man-celebrating-success-6194810/, seconds 0 to 4, by Diva Plavalaguna, Pexels licence.
import random

from pai_act.flow import Flow, breathe, glow, over, run, twinkle


async def delight(robot, size=1.0, speed=1.0):
    """Dips to one side, gives a quick shimmy and lifts its face high with a golden sparkle of delight."""
    side = random.choice((-1, 1))
    # Gather to one side. Three quick pulls of the fists give way to one long lift of the chin.
    gather = {"turn": -13 * side, "tilt": 18 * side, "shoulder": -6, "elbow": -8, "nod": 5}
    spring = {
        "shoulder": 5, "elbow": 11, "nod": 9, "turn": -9 * side, "tilt": 15 * side,
        "sway": 6 * side, "throw": 0.25, "dip": 6,
    }
    beam = {"shoulder": 13, "elbow": 27, "nod": 17, "turn": 6 * side, "tilt": -7 * side}
    await Flow(
        body=[
            (1.4, gather),
            (2.6, spring),
            (3.6, spring | {"turn": -4 * side, "tilt": 9 * side}),
            (4.8, {"shoulder": 4, "elbow": 5, "nod": 5, "dip": 0, "sway": 0}),
            (6, beam),
            (6.35, beam),
            (7.9, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (1.4, run("yellow", 2, width=12, back=0.4, way=side), 0.8),
            (5, over(glow("warm", 0.95), twinkle("white", beats=1.8)), 1),
            (6.4, breathe("warm", 0.4, 0.7), 1.5),
        ],
        beat=0.5 / speed,
        size=size,
        follow=0.45,
    ).play(robot)
