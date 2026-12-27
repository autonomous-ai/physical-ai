NEEDS = ("voice",)
REFLEX = True


async def falling_asleep(robot):
    """Lets out one long breath as a hand puts it to sleep."""
    robot.sound("breath")
