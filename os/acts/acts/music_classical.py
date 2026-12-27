NEEDS = ("body", "light")


async def music_classical(robot, size=1.0, speed=1.0):
    """A flowing dance: sinks low and rises, again and again, turning from side to side."""
    robot.light("warm", level=2)
    await robot.play("music_classical", size=size, speed=speed)
