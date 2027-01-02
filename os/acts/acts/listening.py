# Drawn for `lean`, but three of three strangers saw it listening (3D, 29 Dec).
# Drawn by eye: "and then?" Down and in at once, chin first, eyes up to you; a wait; nearer still, head cocked, one small nod: go on.
# On the real lamp it is the sinking neck and the growing face that are seen as leaning in. The tilt joint alone turns the face
# aside (12 degrees of it: 19), which was read as looking away: here the base turns against it, and the face stays on you.
import math
import random

from pai_act.flow import Flow, glow


async def listening(robot, size=1.0, speed=1.0):
    """Leans in to you, looks up at your face, comes nearer still, head cocked, and gives a small nod: I'm listening, go on."""
    side = random.choice((-1, 1))
    roll = random.uniform(8, 9)

    def cocked(much):
        return {"tilt": much * roll * side, "turn": -1.5 * much * roll * side}

    near = {"shoulder": 0, "elbow": -20, "nod": 0} | cocked(0)
    asks = near | {"nod": 11}
    nearer = {"shoulder": 0, "elbow": -29, "nod": 11} | cocked(0.5)
    waits = nearer | {"nod": 17} | cocked(1)

    def gaze(level):
        # Brightest on the side the head has cocked to.
        return lambda beat, i: glow("yellow", level * (0.75 + 0.25 * math.sin(math.tau * i / 32) * side))(beat, i)

    await Flow(
        body=[
            (0.7, near), (0.85, near), (1.3, asks), (2.2, asks),
            (2.85, nearer), (3.3, waits), (4.4, waits),
            (4.7, waits | {"nod": 6}), (5.1, waits), (5.7, waits),
            (7.2, {}),
        ],
        # A step brighter with each step nearer, a wink with the nod, home with the body.
        light=[
            (0, glow("warm", 0.32)),
            (0.1, glow("yellow", 0.62), 0.6),
            (2.2, gaze(1), 0.65),
            (4.4, gaze(0.55), 0.3),
            (4.7, gaze(1), 0.4),
            (5.7, glow("warm", 0.32), 1.4),
        ],
        beat=random.uniform(0.97, 1.02) / max(0.76, min(speed, 1.25)),
        size=min(size, 1.1),
        follow=0.1,
    ).play(robot, "yellow", face="open")
