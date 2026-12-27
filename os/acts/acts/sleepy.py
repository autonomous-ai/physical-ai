NEEDS = ("body",)


async def sleepy(robot, size=1.0, speed=1.0):
    """Sinks slowly lower and lower until its head hangs, then comes up again: sleepy."""
    await robot.play("sleepy", size=size, speed=speed)
