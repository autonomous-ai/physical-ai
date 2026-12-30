from pai_act.flow import lit


async def shy(robot, size=1.0, speed=1.0):
    """Bends down low and hides its face a moment, turning a little: shy."""
    await lit(robot, "shy", "pink", size=size, speed=speed)
