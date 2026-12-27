NEEDS = ("body",)


async def scanning(robot, size=1.0, speed=1.0):
    """Stretches up and looks slowly far to one side, then far to the other: looking round the room."""
    await robot.play("scanning", size=size, speed=speed)
