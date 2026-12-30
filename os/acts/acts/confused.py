from pai_act.flow import lit


async def confused(robot, size=1.0, speed=1.0):
    """Tips its head to one side and the other, lifting and dipping it: puzzled."""
    await lit(robot, "confused", "purple", "yellow", size=size, speed=speed)
