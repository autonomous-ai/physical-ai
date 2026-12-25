# Learned from: https://commons.wikimedia.org/wiki/File:Mimosa_pudica_(Sensitive_Plant)_vimeo.webm
# 0–4 s, Mem's, CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/).
# Half-second beats. Paired leaves zip shut on contact, stem bends and holds.
# A quick look at the hand. On the second touch the fold goes further.
import random

from pai_act.flow import Flow, glow


async def shrink(robot, size=1.0, speed=1.0):
    """Ducks down and aside at once, takes a quick look back and turns away again: scared."""
    side = random.choice((-1, 1))
    duck = {"turn": 15 * side, "nod": -15, "shoulder": 2, "elbow": -15}
    glance = {"turn": -3 * side, "nod": -2, "shoulder": -2, "elbow": -6}
    away = {"turn": 20 * side, "nod": -17, "shoulder": 4, "elbow": -21}

    def close(beat, pixel):
        # Pinch shut in pairs until just a crescent remains on the near cheek.
        radius = max(4, 16 - 17 * beat)
        distance = abs((pixel + 5 * side) % 32 - 16)
        light = min(1, max(0, radius - distance))
        return (light, 0.72 * light, 0.06)

    flinch = Flow(
        body=[
            (0.8, duck), (2, duck), (3, glance), (3.4, glance),
            (4.5, away), (5, {"turn": 15 * side, "nod": -13}), (5.4, away), (6.2, away),
            (7.4, {"turn": 0, "elbow": -3, "nod": -7}), (8, {}),
        ],
        light=[
            (0, close), (2.1, glow("warm", 0.64), 0.95), (3.45, close, 0.16),
            (5.5, glow("orange", 0.11), 0.7), (6.4, glow("warm", 0.35), 1.6),
        ],
        beat=random.uniform(0.48, 0.5) / speed, size=size, follow=0.5,
    )
    await flinch.play(robot, "yellow")
