async def confused(robot, size=1.0, speed=1.0):
    """Looks a little to one side and the other, its head lifting and dipping: puzzled."""
    await robot.play("confused", size=size, speed=speed)
