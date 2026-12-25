async def tilt(robot, level=1):
    """Tips its head to one side and holds it a moment: listening, or wondering."""
    await robot.gesture("tilt", level=level)
