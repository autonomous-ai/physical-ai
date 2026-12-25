import random


async def goodnight(robot, size=1.0, speed=1.0):
    """Nods goodnight, nestles its head sideways as the warm light goes out and rests in the dark."""
    side = random.choice((-1, 1)) * size
    tuck = robot.move(
        {"nod": 7 * size, "elbow": 5 * size, "seconds": 0.6},
        {"nod": -8 * size, "elbow": -5 * size, "seconds": 0.5},
        {"nod": 2 * size, "turn": 3 * side, "seconds": 0.4},
        {
            "tilt": 21 * side,
            "turn": 5 * side,
            "shoulder": -18 * size,
            "elbow": -19 * size,
            "nod": -11 * size,
            "seconds": 1.5,
            "hold": 1.8,
        },
        hold=0.1,
        pace=speed,
    )
    amber = (120, 42, 3)
    dark = (0, 0, 0)
    robot.light(
        "warm",
        frames=[[c] for c in (amber, amber, amber, (62, 11, 1), dark, dark, dark)],
        step_ms=round(800 / speed),
        beside=tuck,
    )
    await tuck
