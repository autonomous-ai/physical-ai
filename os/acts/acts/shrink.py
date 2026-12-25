# Learned from: https://commons.wikimedia.org/wiki/File:Mimosa_pudica_(Sensitive_Plant)_vimeo.webm
# 0–4 s, Mem's, CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/).
# Half-second beats. The leaflets zip shut on contact, the stem bends out of
# the way and stays there. A glance back at the finger before unfolding.
import random

from pai_act.flow import Flow, glow


async def shrink(robot, size=1.0, speed=1.0):
    """Ducks sharply away and steals one wary look back while still crouched."""
    side = random.choice((-1, 1))
    away = {"turn": 21 * side, "nod": -14, "shoulder": -9, "elbow": -21}
    glance = away | {"turn": -8 * side, "nod": -3, "shoulder": -6, "elbow": -17}

    await Flow(
        body=[
            (1, away), (3.1, away),
            (4.35, glance), (4.95, glance),
            (6.1, {"turn": 8 * side, "nod": -5, "shoulder": -5, "elbow": -15}),
            (7.85, {}),
        ],
        light=[(0, glow((0.33, 0.76, 1), 0.68))],
        beat=random.uniform(0.49, 0.5) / speed, size=size, follow=0.5,
    ).play(robot, "cyan")
