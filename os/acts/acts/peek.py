# Learned from: https://mixkit.co/free-stock-video/girl-hiding-behind-a-tree-17111/
# 0.42–3.25 s, @stusya, Mixkit Restricted License. Movement study only.
import random

from pai_act.flow import Flow, glow, halves


NEEDS = ("body", "light")


async def peek(robot, size=1.0, speed=1.0):
    """Leans out around a corner, looks for a moment, then slips back out of sight."""
    side = random.choice((-1, 1))
    # One hand stays on the tree. The shoulder follows the turn, then the face clears the edge.
    edge = {"turn": -5 * side, "shoulder": -5, "elbow": -4, "nod": -3}
    look = {"shoulder": 21, "turn": 21 * side, "elbow": 12, "nod": 10}
    dim, lit = glow("warm", 0.09), glow("warm", 0.95)
    sliver = halves(lit, dim) if side > 0 else halves(dim, lit)
    await Flow(
        body=[
            (1, edge),
            (3, {"turn": 13 * side, "shoulder": 9, "elbow": 6, "nod": 10}),
            (4.2, look),
            (6.4, look),
            (9.1, {"turn": -3 * side, "shoulder": -3, "elbow": -2, "nod": -2}),
            (9.8, {}),
        ],
        light=[
            (0, glow("warm", 0.32)),
            (0.1, dim, 0.9),
            (1, sliver, 2),
            (3, lit, 1.2),
            (6.4, sliver, 1.3),
            (7.7, dim, 1.4),
            (9.1, glow("warm", 0.32), 0.85),
        ],
        beat=0.28 / speed,
        size=size,
        follow=0.65,
    ).play(robot)
