VOICE = "yawning, sleepy"


async def yawn(robot):
    """Stretches up long with its face to the ceiling, sinks and gives its head a little shake: a big yawn."""
    await robot.move(
        {"shoulder": -4, "elbow": 31, "nod": 17, "seconds": 1.4, "hold": 0.9},
        {"shoulder": -10, "elbow": -16, "nod": -17, "seconds": 1.1, "hold": 0.1},
        {"shoulder": -8, "elbow": -12, "nod": -10, "tilt": 9},
        {"shoulder": -8, "elbow": -12, "nod": -10, "tilt": -9},
        hold=0.1,
    )
