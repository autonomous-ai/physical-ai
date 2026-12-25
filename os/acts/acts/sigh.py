VOICE = "sighs"


async def sigh(robot):
    """Rises on a breath, then lets it all out and sinks, its head low: a sigh."""
    await robot.move(
        {"shoulder": 4, "elbow": 16, "nod": 8, "seconds": 0.7, "hold": 0.15},
        {"shoulder": -14, "elbow": -25, "nod": -17, "seconds": 1.3, "hold": 0.6},
    )
