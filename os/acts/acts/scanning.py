from pai_act.flow import lit


async def scanning(robot, size=1.0, speed=1.0):
    """Stretches up and looks slowly far to one side, then far to the other: looking round the room."""
    await lit(robot, "scanning", "cyan", "white", size=size, speed=speed)
