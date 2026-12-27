NEEDS = ("body",)


async def shy(robot, size=1.0, speed=1.0):
    """Bends down low and hides its face a moment, turning a little: shy."""
    await robot.play("shy", size=size, speed=speed)
