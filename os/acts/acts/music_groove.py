NEEDS = ("body", "light")


async def music_groove(robot, size=1.0, speed=1.0):
    """A steady dance on the beat: rocks back with its head up, then dips forward."""
    robot.light("warm", level=2)
    await robot.play("music_groove", size=size, speed=speed)
