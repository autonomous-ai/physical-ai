NEEDS = ("body", "light")


async def music_chill(robot, size=1.0, speed=1.0):
    """A mellow dance: sweeps wide from side to side."""
    robot.light("warm", level=2)
    await robot.play("music_chill", size=size, speed=speed)
