# Drawn by eye: it hoped, and the answer is no. The head falls first; the arm stands a moment longer, then gives way in two goes.
import random

from pai_act.flow import Flow, fill, glow


async def droop(robot, size=1.0, speed=1.0):
    """Leans to you full of hope, then its head falls, and the arm gives way under it in two goes: it loses heart."""
    side = random.choice((-1, 1))
    hope = {"shoulder": 3, "elbow": 7, "nod": 14, "tilt": -5 * side}
    fallen = {"shoulder": 3, "elbow": 5, "nod": -16, "tilt": 3 * side}
    half = {"shoulder": 3, "elbow": -12, "nod": -15, "tilt": 6 * side, "turn": 4 * side}
    low = {"shoulder": 3, "elbow": -26, "nod": -15, "tilt": 9 * side, "turn": 7 * side}
    lowest = {"shoulder": 3, "elbow": -30, "nod": -18, "tilt": 12 * side, "turn": 9 * side}
    blue = (0, 0.2, 1)
    await Flow(
        body=[
            (1.1, hope),
            (1.8, hope),
            (2.5, fallen),
            (3.3, fallen),
            (4.2, half),
            (4.6, half),
            (5.7, low),
            (6.2, low),
            # One last bit of weight goes out of it.
            (6.8, lowest),
            (7.5, lowest),
            (9.1, {}),
        ],
        # Hope lights it up; it goes out as the head falls, blue comes up in its place and drains with each go of the arm.
        light=[
            (0, glow("warm", 0.4)),
            (0.1, glow("yellow", 1), 1),
            (1.75, glow("yellow", 0.03), 0.3),
            (2.1, glow(blue, 0.8), 0.6),
            (3.3, fill(blue, 2.6, level=0.8, back=0.12, down=True), 0.1),
            (7.5, glow("warm", 0.4), 1.6),
        ],
        beat=random.uniform(0.97, 1.01) / max(speed, 0.72),  # no slower: one move is at most 13 s on the lamp
        size=size,
        follow=0.2,
    ).play(robot, "blue", face="heavy")
