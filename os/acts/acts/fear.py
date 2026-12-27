NEEDS = ("body",)


async def fear(robot, size=1.0, speed=1.0):
    """Starts up, shrinks back low, then looks to one side and the other: uneasy, something isn't right."""
    await robot.play("fear", size=size, speed=speed)
