NEEDS = ("body",)


async def sad(robot, size=1.0, speed=1.0):
    """Lifts its head as in a sigh, then sinks slowly until it hangs low: sad, or sorry for them."""
    await robot.play("sad", size=size, speed=speed)
