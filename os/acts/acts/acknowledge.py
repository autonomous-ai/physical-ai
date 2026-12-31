# Drawn by eye: somebody called across a room: eyes up at once, one short dip of the head, and the eyes stay on you.
import random

from pai_act.flow import Flow, glow


async def acknowledge(robot, size=1.0, speed=1.0):
    """Looks up at you at once, gives one crisp dip of the head, and stays on you, head tilted, warm: got it."""
    side = random.choice((-1, 1))
    dip = random.uniform(13, 14.5)
    up = {"elbow": 4, "nod": 7, "tilt": 0}
    down = {"elbow": -9, "nod": -dip, "tilt": 2 * side}
    with_you = {"elbow": 3, "nod": 5, "tilt": 10.5 * side}
    settled = {"elbow": 2, "nod": 4, "tilt": 8.5 * side}
    await Flow(
        body=[(0.3, up), (0.55, up), (0.98, down), (1.06, down), (1.5, with_you), (2.1, with_you), (2.7, settled), (3.4, {})],
        # Lit as the eyes come up, dimmed by the dip, brightest as the head comes back to you, resting with the body.
        light=[
            (0, glow("warm", 0.3)),
            (0.03, glow("warm", 0.7), 0.27),
            (0.55, glow("warm", 0.35), 0.43),
            (1.06, glow("warm", 1), 0.44),
            (2.1, glow("warm", 0.6), 0.6),
            (2.7, glow("warm", 0.3), 0.7),
        ],
        beat=random.uniform(0.97, 1.03) / min(speed, 1.3),
        size=size,
        follow=0.0,
    ).play(robot, "warm", face="open")
