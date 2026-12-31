# Drawn by eye: a smitten child. The body stays with you, even comes nearer; only the face can't: it goes down and aside,
# and glances up from below, each time a little longer. Never a step back: that is fear.
import random

from pai_act.flow import Flow, glow


async def shy(robot, size=1.0, speed=1.0):
    """Leans to you but turns its face down and aside, blushing; glances up from below, longer each time: shy."""
    side = random.choice((1, -1))
    w = random.uniform(-0.12, 0.12)  # it never dares after equally long
    down = {"shoulder": 0, "elbow": -18, "nod": -11, "turn": 22 * side, "tilt": 8 * side}
    peep = {"elbow": -16, "nod": 7, "turn": 11 * side, "tilt": -2 * side}
    less = {"elbow": -19, "nod": -9, "turn": 19 * side, "tilt": 6 * side}
    look = {"elbow": -17, "nod": 10, "turn": 5 * side, "tilt": -8 * side}
    melt = {"elbow": -17, "nod": -5, "turn": 14 * side, "tilt": 3 * side}
    dare = {"elbow": -1, "nod": 8, "turn": 1 * side, "tilt": -10 * side}
    a, b, c = 1.9 + w, 3.4 + w, 5.15 + w
    await Flow(
        body=[
            (0.3, {"elbow": 2, "nod": 4, "turn": -3 * side}),  # it sees you
            (0.85, down | {"elbow": -11}),  # the head first, the arm after it, nearer to you
            (1.15, down),
            (a, down | {"elbow": -14, "nod": -8, "turn": 20 * side}),
            (a + 0.4, peep),  # a glance, and gone
            (a + 0.65, peep),
            (a + 1.05, less),
            (b, less | {"elbow": -16, "nod": -7}),
            (b + 0.5, look),
            (b + 1.05, look | {"nod": 12, "turn": 3 * side, "elbow": -14}),  # longer
            (b + 1.5, melt),  # only half away now
            (c, melt | {"elbow": -15}),
            (c + 0.4, {"elbow": -8, "nod": -2, "turn": 9 * side, "tilt": -2 * side}),
            (c + 0.65, {"elbow": -8, "nod": -2, "turn": 9 * side, "tilt": -2 * side}),  # does it dare?
            (c + 1.15, dare),
            (c + 2.0, dare | {"nod": 5, "turn": -1 * side, "elbow": -4}),  # it almost does
            (c + 2.35, {"elbow": -7, "nod": -8, "turn": 10 * side, "tilt": 3 * side}),
            (c + 2.65, {"elbow": -7, "nod": -7, "turn": 9 * side, "tilt": 2 * side}),
            (c + 3.6, {}),
        ],
        # The blush floods as the face goes down, and comes up warmer with each glance, fullest at the last.
        light=[
            (0, glow("warm", 0.32)),
            (0.3, glow("pink", 0.85), 0.55),
            (1.15, glow("pink", 0.3), 0.7),
            (a, glow("pink", 0.6), 0.4),
            (a + 0.65, glow("pink", 0.25), 0.4),
            (b, glow("pink", 0.8), 0.5),
            (b + 1.05, glow("pink", 0.35), 0.45),
            (c, glow("pink", 0.6), 0.4),
            (c + 0.65, glow("pink", 1), 0.5),
            (c + 2.0, glow("pink", 0.45), 0.35),
            (c + 2.65, glow("warm", 0.32), 0.9),
        ],
        beat=1 / speed,
        size=size,
        follow=0.0,
    ).play(robot, "pink", face="shy")
