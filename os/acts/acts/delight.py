# Drawn by eye: a child peeps into the box, and it is the very thing. Up it pops to you, caught; then the joy bubbles over.
# The pop is shock's, which four of five called a glad surprise; what comes after it is no stare but hops, each its own
# size, and the face never goes under: deep bows laugh, wags greet, one slow rise is a stretch. The shoulder never moves.
import random

from pai_act.flow import Flow, burst, glow, over


async def delight(robot, size=1.0, speed=1.0):
    """Peeps down at something, pops up at you, caught, then bubbles over in quick hops and beams at you, close: delighted!"""
    side = random.choice((-1, 1))
    w = random.uniform(-0.05, 0.08)  # how long it is caught
    gold, honey = (1.0, 0.7, 0.04), (1.0, 0.56, 0.06)

    def at(elbow, nod, turn=0.0, tilt=0.0):
        return {"elbow": elbow, "nod": nod, "turn": turn * side, "tilt": tilt * side}

    h = 1.95 + w  # the first hop
    b = h + 2.3  # close to you, beaming
    await Flow(
        body=[
            # What's this?
            (0.5, at(-17, -7, 12)),
            (0.68, at(-18, -6, 11)),
            # Oh! The head finds you first, the arm shoots up after it, and it is caught there.
            (1.0, at(-13, 9, 3)),
            (1.55, at(11, 15.5, -2)),
            (h - 0.12, at(9.5, 13, -2)),
            # And it bubbles over: head and arm drop together, only as far as level, and it is tossed up again.
            (h + 0.45, at(-9, 1, 3, 3)),
            (h + 0.98, at(11, 15.5, -1, -4)),
            # A small quick one on top of it, and half of another.
            (h + 1.24, at(4, 6, 0, 0)),
            (h + 1.52, at(10, 15, 1, 4)),
            (h + 1.75, at(7, 9, 2, 4)),
            # Then to you, close, the face right up; it can't get enough of you.
            (b, at(-12, 17, 4, 8)),
            (b + 0.7, at(-8, 14, 4, 9)),
            # One more bubble gets out.
            (b + 0.98, at(-10, 5, 3, 6)),
            (b + 1.36, at(3, 16, 2, 8)),
            (b + 2.0, at(-4, 13, 3, 7)),
            (b + 3.0, {}),
        ],
        # Low while it peeps, bursts open as it pops up, swells with every hop, and stays full on you.
        light=[
            (0, glow("warm", 0.4)),
            (0.1, glow(honey, 0.3), 0.4),
            (0.86, over(burst((1.0, 0.86, 0.45), beats=3, low=0.6), glow(gold, 0.8)), 0.15),
            (h - 0.1, glow(honey, 0.45), 0.4),
            (h + 0.5, glow(gold, 1), 0.4),
            (h + 0.98, glow(honey, 0.6), 0.25),
            (h + 1.26, glow(gold, 1), 0.25),
            (h + 1.6, glow(gold, 0.8), 0.6),
            (b + 0.65, glow(honey, 0.6), 0.3),
            (b + 1.0, glow(gold, 1), 0.3),
            (b + 2.0, glow("warm", 0.4), 0.9),
        ],
        beat=random.uniform(0.98, 1.03) / min(max(speed, 0.85), 1.1),
        size=min(1 + (size - 1) * 0.7, 1.02),  # a small one still has to be seen
        follow=0.0,
    ).play(robot, "yellow", face="smile")
