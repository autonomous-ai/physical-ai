NEEDS = ("body", "light")


async def music_hiphop(robot, size=1.0, speed=1.0):
    """A bouncy dance: drops low, then springs up with its head back, turned a little to one side."""
    robot.light("warm", level=2)
    await robot.play("music_hiphop", size=size, speed=speed)
