from pai_act.flow import lit


async def excited(robot, size=1.0, speed=1.0):
    """Springs forward and bounces up and down, fast, again and again: can't keep still."""
    await lit(robot, "excited", "orange", "yellow", size=size, speed=speed)
