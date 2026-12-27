NEEDS = ("body", "light")


async def music_hype(robot, size=1.0, speed=1.0):
    """The wildest and longest dance: head thrown back, the whole body bounces and swings from side to side."""
    robot.light("warm", level=2)
    await robot.play("music_hype", size=size, speed=speed)
