# Drawn by eye: four places, told apart by height as much as by side, since one side may be cut to 7 degrees: up high on
# one side, down low on the other, out from there into the distance, something near on the first. Then you.
import random

from pai_act.flow import Flow, glow


async def curious(robot, size=1.0, speed=1.0):
    """Something up there: stretches up to it, bends down to the other thing, peers at both, then looks at you."""
    side = random.choice((-1, 1))
    w = random.uniform(-0.1, 0.1)

    def look(elbow, nod, turn, tilt=0):
        return {"elbow": elbow, "nod": nod, "turn": turn * side, "tilt": tilt * side}

    a, b, c, d = 2.0 + w, 4.2 + w, 5.6, 7.25
    await Flow(
        body=[
            # Up there? The face goes first, the arm stretches after it, and it looks along what it found.
            (0.55, look(2, 8, 13)), (1.15, look(10, 14, 20, 3)), (a, look(12, 11, 21, 5)),
            # Down across to the other side: a short stop on the way, then low and nearer, the face up enough to be seen: hanging is sad.
            (a + 0.6, look(7, -3, 5, 1)), (a + 0.8, look(6, -4, 3)),
            (a + 1.45, look(-15, -5, -17, -3)), (b, look(-20, 1, -21, -6)),
            # From there out into the distance: the face lifts, the arm follows.
            (b + 0.5, look(-8, 9, -21, -2)), (c, look(5, 8, -18)),
            # Something nearer on the first side, a shorter look.
            (c + 0.75, look(7, -5, 15, 2)), (d - 0.3, look(4, -7, 17, 4)),
            # And you.
            (d + 0.35, look(4, 7, 0, 3)), (d + 0.95, look(2, 5, 0, 4)),
            (d + 1.95, {}),
        ],
        # One colour, never dark: a little brighter at each thing it looks at, brightest at you.
        light=[
            (0, glow("warm", 0.45)),
            (0.7, glow("warm", 0.85), 0.6),
            (a, glow("warm", 0.55), 0.6),
            (a + 1.1, glow("warm", 0.9), 0.6),
            (c, glow("warm", 0.6), 0.6),
            (d - 0.1, glow("warm", 1), 0.5),
            (d + 0.95, glow("warm", 0.4), 0.9),
        ],
        beat=random.uniform(0.98, 1.02) / max(0.95, min(speed, 1.15)),
        size=min(size, 1.04),
        follow=0.0,
    ).play(robot, "warm", face="open")
