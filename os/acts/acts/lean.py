async def lean(robot, level=1):
    """Leans in a little toward them, holds a moment and eases back: close, I'm with you."""
    await robot.gesture("lean", level=level)
