NEEDS = ("body",)


async def stretching(robot, size=1.0, speed=1.0):
    """Stretches up and forward as long as it gets, its head up, then settles."""
    await robot.play("stretching", size=size, speed=speed)
