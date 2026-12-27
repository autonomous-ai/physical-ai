NEEDS = ("body",)


async def happy_wiggle(robot, size=1.0, speed=1.0):
    """Throws its head up again and again and swings to one side and the other in between: happy."""
    await robot.play("happy_wiggle", size=size, speed=speed)
