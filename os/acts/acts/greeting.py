NEEDS = ("body",)


async def greeting(robot, size=1.0, speed=1.0):
    """Dips a little, then reaches out toward them and comes back: hello."""
    await robot.play("greeting", size=size, speed=speed)
