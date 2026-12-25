import random

from pai_act.flow import PIXELS, Flow, breathe, glow


def closing(beats):
    """Goes out from the top round both sides, one pixel after another, down to a last dot."""

    def paint(beat, i):
        left = (PIXELS / 2 + 1) * (1 - min(1.0, beat / beats)) + 1.2
        far = abs(i - PIXELS / 2)
        lit = max(0.0, min(1.0, left - far))
        return (0.35 * lit, 0.55 * lit, 0.9 * lit)

    return paint


async def shh(robot, size=1.0, speed=1.0):
    """Glances about, leans in close as with a secret, and its light goes out round the ring, one by one, down to a last dot: shhh."""
    side = random.choice((-1, 1))
    look = {"shoulder": 4, "elbow": 4, "nod": 0}
    close = {"shoulder": 19, "elbow": -8, "nod": 12, "turn": 0, "tilt": 17 * side}
    hush = Flow(
        body=[
            (1.6, look | {"turn": 20 * side}), (2.4, look | {"turn": 20 * side}),
            (4.4, look | {"turn": -18 * side}), (5.2, look | {"turn": -18 * side}),
            (8, close), (13.6, close),
            (17, {}),
        ],
        light=[(0, glow((0.35, 0.55, 0.9), 0.9)), (7.6, closing(4.6), 0.1), (14, breathe((0.35, 0.55, 0.9), 0.06, 0.4, 6), 2)],
        beat=0.42 / speed,
        size=size,
    )  # fmt: skip
    going = hush.play(robot, "blue")
    await hush.at(7.8)
    robot.say(random.choice(("[whispers, long, gentle] Shhhhhhhh...", "[whispers, close, secretive] Shh... shhhhhh...")))
    await going
