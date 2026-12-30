from pai_act.flow import lit


async def sad(robot, size=1.0, speed=1.0):
    """Lifts its head as in a sigh, then sinks slowly until it hangs low: sad, or sorry for them."""
    await lit(robot, "sad", "blue", size=size, speed=speed)
