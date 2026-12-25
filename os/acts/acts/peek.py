async def peek(robot, level=1):
    """A quick small turn to one side, its head a little up, and straight back: what's there?"""
    await robot.gesture("peek", level=level)
