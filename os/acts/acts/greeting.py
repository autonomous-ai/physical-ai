from pai_act.flow import lit


async def greeting(robot, size=1.0, speed=1.0):
    """Dips a little, then reaches out toward them and comes back: hello."""
    await lit(robot, "greeting", "orange", "yellow", size=size, speed=speed)
