NEEDS = ("body", "light")


async def music_jazz(robot, size=1.0, speed=1.0):
    """A light dance: dips forward on the beat and comes up, shifting a little from side to side."""
    robot.light("warm", level=2)
    await robot.play("music_jazz", size=size, speed=speed)
