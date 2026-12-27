NEEDS = ("voice",)
REFLEX = True


async def waking(robot):
    """A soft "hm?" as somebody wakes it."""
    robot.sound("hm")
