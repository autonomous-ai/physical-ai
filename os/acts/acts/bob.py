# Drawn by eye: hip, hip, hooray! The time is spent at the top, open and shining; the dips between are short, the face on you.
# The elbow alone does the hops and the shoulder never moves. The chin comes up in each dip, so none is a bow or a nod.
import random

from pai_act.flow import Flow, burst, glow, over, run


async def bob(robot, size=1.0, speed=1.0):
    """Springs up and holds it, shining; again, higher; then highest of all, wiggling, light racing round: cheerful."""
    side = random.choice((-1, 1))
    more = random.uniform(0.94, 1.0)

    def dip(deep):
        return {"elbow": -deep, "nod": 17, "turn": 0, "tilt": 0}

    def high(tall, nod, way=0):
        # Turn and tilt to the same side: that is what shows of a cocked head.
        return {"elbow": tall, "nod": nod, "turn": 7 * way * side, "tilt": 9 * way * side}

    gold = (1.0, 0.72, 0.03)
    await Flow(
        body=[
            # Hip!
            (0.3, dip(9) | {"nod": 10}),
            (0.7, high(3 * more, 13, 0.3)),
            (1.0, high(5 * more, 11, 0.4)),
            # Hip!
            (1.38, dip(10)),
            (1.88, high(8.5 * more, 11, -0.6)),
            (2.28, high(10 * more, 9.5, -0.8)),
            # A last short dip...
            (2.8, dip(14)),
            # ...hooray! Up as far as it goes, and it wiggles there, each less than the last.
            (3.45, high(13.5, 8, 0.2)),
            (3.77, high(12.5, 9, 0.85)),
            (4.13, high(13.5, 8, -0.75)),
            (4.45, high(12.5, 9, 0.35)),
            # Down only halfway, proud, beaming at you.
            (5.0, high(1, 13, 0.8)),
            (5.6, high(4, 14, 1)),
            (6.5, {}),
        ],
        # Low in each dip, open and full for each hold; the last one races round the ring, and glows on while it is proud.
        light=[
            (0, glow("warm", 0.35)),
            (0.03, glow("warm", 0.12), 0.2),
            (0.5, burst(gold, 6, 0.5), 0.15),
            (1.0, glow("warm", 0.12), 0.3),
            (1.6, burst(gold, 6, 0.5), 0.15),
            (2.28, glow("warm", 0.08), 0.4),
            (3.1, burst(gold, 6, 0.5), 0.15),
            (3.45, over(glow(gold, 0.45), run(gold, 0.6, 20, 0.45)), 0.2),
            (4.5, glow(gold, 0.85), 0.5),
            (5.6, glow("warm", 0.35), 0.9),
        ],
        beat=random.uniform(0.98, 1.03) / min(max(speed, 0.85), 1.05),
        size=min(size, 1.0),
        follow=0.1,
    ).play(robot, "yellow", face="smile")
