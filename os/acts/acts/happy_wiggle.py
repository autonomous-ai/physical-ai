# Drawn by eye: a dog whose person is home. It comes to you, face up, and its whole back end wags.
import random

from pai_act.flow import Flow, glow


async def happy_wiggle(robot, size=1.0, speed=1.0):
    """Throws its head up at you, leans in and wags all over, beams at you and wags once more: happy to see you."""
    side = random.choice((-1, 1))
    much = random.uniform(0.92, 1.0)

    # Hips and head swing out together: apart they cancel out, seen from in front.
    def wag(way, elbow, nod=13):
        return {"shoulder": 3, "elbow": elbow, "nod": nod, "turn": 9 * way * much * side, "tilt": 10.5 * way * much * side}

    toss = {"shoulder": 3, "elbow": 22, "nod": 16, "turn": 3 * side, "tilt": 4 * side}
    beam = {"shoulder": 3, "elbow": 23, "nod": 16, "turn": 6 * side, "tilt": 12 * side}
    love = (1.0, 0.62, 0.04)  # gold, a little warmer than yellow
    full, half = glow(love, 1), glow(love, 0.45)
    await Flow(
        body=[
            (0.45, {"shoulder": 1, "elbow": -7, "nod": -5}),
            (1.15, toss),
            (1.45, toss),
            (2.05, wag(-1, 4)),
            (2.47, wag(0.9, 0)),
            (2.87, wag(-1, 5)),
            (3.27, wag(0.8, -1)),
            (3.69, wag(-0.75, 2)),
            (4.4, beam),
            (5.2, beam),
            (5.6, wag(-0.8, 13, 9)),
            (5.96, wag(0.7, 16, 14)),
            (6.32, wag(-0.5, 12, 11)),
            (6.75, {"shoulder": 3, "elbow": 11, "nod": 12, "turn": 0, "tilt": 5 * side}),
            (7.9, {}),
        ],
        # Up with the toss, a swell on every other wag, full and still while it beams, and down with the body.
        light=[
            (0, glow("warm", 0.35)),
            (0.05, glow("warm", 0.12), 0.4),
            (0.5, full, 0.6),
            (1.5, half, 0.5),
            (2.07, full, 0.4),
            (2.47, half, 0.4),
            (2.87, full, 0.4),
            (3.27, half, 0.42),
            (3.69, full, 0.7),
            (5.2, half, 0.4),
            (5.6, full, 0.36),
            (6.32, glow("warm", 0.35), 1.5),
        ],
        beat=random.uniform(0.97, 1.04) / min(max(speed, 0.88), 1.1),
        size=min(size, 1.05),
        follow=0.12,
    ).play(robot, "yellow", face="smile")
