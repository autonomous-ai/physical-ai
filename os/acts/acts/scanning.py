async def scanning(robot, size=1.0, speed=1.0):
    """Stretches up and looks far to one side, then far to the other: searching the whole room for something."""
    await robot.play("scanning", size=size, speed=speed)
