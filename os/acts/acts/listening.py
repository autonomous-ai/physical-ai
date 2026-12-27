NEEDS = ("body",)


async def listening(robot, size=1.0, speed=1.0):
    """Turns a little, lifts its head and holds still a moment: I'm listening."""
    await robot.play("listening", size=size, speed=speed)
