NEEDS = ("body",)


async def headshake(robot, size=1.0, speed=1.0):
    """Shakes its head from side to side: no."""
    await robot.play("headshake", size=size, speed=speed)
