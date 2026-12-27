NEEDS = ("body",)


async def acknowledge(robot, size=1.0, speed=1.0):
    """Straightens up toward them, then settles back with a small turn: I heard you."""
    await robot.play("acknowledge", size=size, speed=speed)
