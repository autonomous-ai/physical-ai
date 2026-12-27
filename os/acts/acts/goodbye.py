NEEDS = ("body",)


async def goodbye(robot, size=1.0, speed=1.0):
    """Leans back, sinks low in one bow and comes up again: goodbye."""
    await robot.play("goodbye", size=size, speed=speed)
