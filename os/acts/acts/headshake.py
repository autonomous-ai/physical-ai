from pai_act.flow import lit


async def headshake(robot, size=1.0, speed=1.0):
    """Shakes its head from side to side: no."""
    await lit(robot, "headshake", "red", "orange", size=size, speed=speed)
