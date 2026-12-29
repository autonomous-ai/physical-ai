from pai_act.flow import lit


async def sleepy(robot, size=1.0, speed=1.0):
    """Sinks slowly lower and lower until its head hangs, then comes up again: sleepy."""
    await lit(robot, "sleepy", (1, 0.3, 0), "orange", size=size, speed=speed)
