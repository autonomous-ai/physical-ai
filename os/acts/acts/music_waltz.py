NEEDS = ("body", "light")


async def music_waltz(robot, size=1.0, speed=1.0):
    """A slow dance: leans back with its head up and sways from side to side in long waves."""
    robot.light("warm", level=2)
    await robot.play("music_waltz", size=size, speed=speed)
