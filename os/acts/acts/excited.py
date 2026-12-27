NEEDS = ("body",)


async def excited(robot, size=1.0, speed=1.0):
    """Springs forward and bounces up and down, fast, again and again: can't keep still."""
    await robot.play("excited", size=size, speed=speed)
