# Drawn by eye: it can't face you. It turns away and hangs its head, sobs twice, hopes at you once, and gives up.
import math
import random

from pai_act.flow import Flow, glow

BLUE = (0, 0.2, 1)


async def sad(robot, size=1.0, speed=1.0):
    """Turns its face away and down, sobs twice, looks up at you hoping, then gives up and sinks away again: so sad."""
    side = random.choice((-1, 1))
    away = {"elbow": -3, "nod": -7, "tilt": 3 * side, "turn": 20 * side}
    hung = {"elbow": -19, "nod": -15, "tilt": 8 * side, "turn": 21 * side}
    hope = {"elbow": -11, "nod": 9, "tilt": 7 * side, "turn": 2 * side}
    more = {"elbow": -6, "nod": 13, "tilt": 9 * side, "turn": 0}
    given_up = {"elbow": -13, "nod": -10, "tilt": 6 * side, "turn": 11 * side}
    lowest = {"elbow": -29, "nod": -17, "tilt": 9 * side, "turn": 18 * side}

    def tear(beats, level, rest):
        # The ring is a thin blue; on the side turned to you one bright drop runs from the top down, and it dims behind it.
        def paint(beat, i):
            along = (i if side < 0 else -i) % 32
            thin = level * (1 - 0.5 * min(1, beat / beats))
            if along > 16:
                return glow(BLUE, thin)(beat, i)
            head = 17 * min(1, beat / beats) ** 1.4
            drop = math.exp(-(((along - head) / 1.6) ** 2)) * max(0, min(1, 1.15 - beat / beats) / 0.5)
            behind = rest if along < head else thin
            return glow(BLUE, min(1, max(behind, drop)))(beat, i)

        return paint

    await Flow(
        body=[
            (0.75, away),
            (1.75, hung),
            (2.2, hung | {"elbow": -21, "nod": -16}),
            # Two catches of breath: quick up, slow down, the second one smaller and too soon.
            (2.42, {"elbow": -13, "nod": -5}), (2.85, {"elbow": -23, "nod": -16}),
            (3.03, {"elbow": -18, "nod": -9}), (3.6, {"elbow": -25, "nod": -17}),
            (4.5, hope), (5.6, more),
            (6.2, given_up), (6.45, given_up), (7.3, lowest),
            (8.0, {"elbow": -26, "nod": -14, "turn": 16 * side}),
            (9.2, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.05, glow(BLUE, 0.45), 0.8),
            (1.75, glow(BLUE, 0.22), 0.45),
            (2.2, glow(BLUE, 0.7), 0.18), (2.45, glow(BLUE, 0.2), 0.4),
            (2.85, glow(BLUE, 0.5), 0.15), (3.05, glow(BLUE, 0.16), 0.5),
            (3.7, glow(BLUE, 0.4), 0.8),
            # The tear runs while it looks at you, and what is left goes out as it turns away.
            (4.55, tear(1.3, 0.4, 0.04), 0.2),
            (6.1, glow(BLUE, 0.06), 0.9),
            (7.7, glow("warm", 0.4), 1.4),
        ],
        beat=random.uniform(0.97, 1.01) / speed,
        size=size,
        follow=0.2,
    ).play(robot, "blue", face="open")
