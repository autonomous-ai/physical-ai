# Learned from a silent film of 1925, public domain, picture by picture: the fright, and the floor.
# One snap up and back, the breath held, then backing away and down in jerks, the eyes never off it.
# Times are seconds.
import random

from pai_act.flow import Flow, breathe, burst, glow


async def startle(robot, size=1.0, speed=1.0):
    """Jumps up and back with a white flash, freezes trembling, then shrinks away in jerks with its eyes on you: startled."""
    side = random.choice((-1, 1))
    ice = (0.72, 0.9, 1)
    unknowing = {"shoulder": 10, "elbow": -6, "nod": -13, "turn": -4 * side, "tilt": 5 * side}
    shock = {"shoulder": -6, "elbow": 24, "nod": 17, "turn": 5 * side, "tilt": -14 * side}
    # Turned away from it, and only the face still there.
    away = {"shoulder": -28, "elbow": -22, "nod": 17, "turn": 17 * side, "tilt": -19 * side}
    shaking = {"sway": 5, "side": 0.34, "throw": 0.7}

    def back(share, **more):
        return {joint: shock[joint] + (away[joint] - shock[joint]) * share for joint in shock} | more

    await Flow(
        body=[
            (0.32, unknowing),
            # Even all the way, not swelling and fading: that is what makes it a snap.
            (0.43, {j: unknowing[j] + (shock[j] - unknowing[j]) * 0.1 for j in shock}),
            (0.88, {j: unknowing[j] + (shock[j] - unknowing[j]) * 0.92 for j in shock}),
            (1.0, shock),
            (1.25, shock | shaking | {"elbow": 20, "nod": 13}),  # too far, and it settles
            (1.75, shock | {"elbow": 21, "nod": 14}),
            # It is still there: a second, smaller start, further back and round. Then it leans to see.
            (2.0, shock | {"shoulder": -10, "elbow": 22, "nod": 17, "turn": 13 * side, "tilt": -25 * side}),
            (2.7, shock | {"shoulder": -9, "elbow": 21, "nod": 15, "turn": 11 * side, "tilt": -22 * side}),
            (3.2, shock | {"shoulder": -3, "elbow": 21, "nod": 11, "turn": 2 * side, "tilt": -6 * side}),
            (3.6, shock | {"shoulder": -4, "elbow": 22, "nod": 12, "turn": 1 * side, "tilt": -4 * side}),
            # Back and down: a jerk, a stop, a jerk.
            (4.1, back(0.02, nod=17)),
            (4.7, back(0.26)),
            (5.0, back(0.3)),
            (5.45, back(0.62)),
            (5.65, back(0.66)),
            (6.05, back(0.9)),
            (6.4, back(0.92)),
            (6.8, away),
            (7.0, away | {"sway": 0}),
            # A look past it, one way and the other; then it shakes it off.
            (7.6, away | {"elbow": -12, "turn": 2 * side, "tilt": 16 * side}),
            (8.3, {"shoulder": -14, "elbow": 2, "nod": 10, "turn": -4 * side, "tilt": -16 * side}),
            (8.7, {"shoulder": -6, "elbow": 6, "nod": 2, "turn": 0, "tilt": 0, "sway": 5, "side": 0.4, "throw": 0.6}),
            (9.3, {"shoulder": 0, "elbow": 4, "nod": -2}),
            (9.9, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.45, burst("white", 1.6, low=0.75, start=16), 0.12),
            (1.3, breathe(ice, 0.45, 0.95, 0.7), 0.5),  # its heart
            (4.3, breathe(ice, 0.35, 0.6, 1.1), 2),
            (7.6, glow("warm", 0.4), 1.4),
        ],
        beat=1 / speed,
        size=size * random.uniform(0.96, 1.0),
        follow=0.2,
    ).play(robot, "white")
