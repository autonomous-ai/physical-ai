NEEDS = ("voice",)
REFLEX = True


async def hm(robot):
    """A soft "hm?": it felt a tap on its head and listens."""
    robot.sound("hm")
