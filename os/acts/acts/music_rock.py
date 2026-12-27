NEEDS = ("body", "light")


async def music_rock(robot, size=1.0, speed=1.0):
    """A hard dance: pumps up and down, quick and big, while it swings from side to side."""
    robot.light("warm", level=2)
    await robot.play("music_rock", size=size, speed=speed)
