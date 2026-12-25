import random


async def butterfly(robot, size=1.0, speed=1.0):
    """Flutters up in a zigzag, pink wings opening and closing, then dips to land."""
    side = random.choice((-1, 1))
    flight = (
        # Bank, turn, lift. Two small wing beats, a high crossing, then settle.
        (14, 8, 9), (-5, 12, 4), (15, 12, 15), (-9, 2, 10),
        (-16, -11, 19), (4, -14, 12), (-13, -10, 8), (5, -3, -3),
    )
    poses = [
        {
            "tilt": bank * side * size,
            "turn": turn * side * size,
            "elbow": lift * size,
            "nod": -lift * size / 2,
            "seconds": 0.46,
        }
        for bank, turn, lift in flight
    ]
    move = robot.move(*poses, hold=0, pace=speed)
    # Two pairs of wings open and close together on the ring.
    wings = [
        [(230, 72, 158) if abs(i % 8 - 3.5) < width else (28, 10, 61) for i in range(32)]
        for width in (1, 2, 4, 3, 2)
    ]
    robot.light("pink", frames=wings * 7, step_ms=round(160 / speed), beside=move)
    await move
