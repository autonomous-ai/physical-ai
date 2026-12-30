from pai_act.flow import lit


async def curious(robot, size=1.0, speed=1.0):
    """Turns to one side and leans in for a close look, then looks up to the other side: what is that?"""
    await lit(robot, "curious", "blue", "cyan", size=size, speed=speed)
