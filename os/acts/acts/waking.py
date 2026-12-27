REFLEX = True


async def waking(robot):
    """A sleepy "mmm?" as somebody wakes it."""
    robot.sound("waking")
