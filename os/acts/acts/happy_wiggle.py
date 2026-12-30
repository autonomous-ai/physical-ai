from pai_act.flow import lit


async def happy_wiggle(robot, size=1.0, speed=1.0):
    """Throws its head up again and again and swings to one side and the other in between: happy."""
    await lit(robot, "happy_wiggle", "orange", "yellow", size=size, speed=speed)
