from pai_act.flow import lit


async def playful(robot, size=1.0, speed=1.0):
    """Swings from side to side, its head tilting with it: in the mood to play."""
    await lit(robot, "playful", "green", "yellow", size=size, speed=speed)
