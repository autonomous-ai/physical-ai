from pai_act.flow import lit


async def goodbye(robot, size=1.0, speed=1.0):
    """Leans back, sinks low in one bow and comes up again: goodbye."""
    await lit(robot, "goodbye", "orange", "pink", size=size, speed=speed)
