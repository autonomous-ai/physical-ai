from pai_act.flow import lit


async def fear(robot, size=1.0, speed=1.0):
    """Starts up, shrinks back low, then looks to one side and the other: uneasy, something isn't right."""
    await lit(robot, "fear", "purple", (0.75, 0.85, 1), size=size, speed=speed)
