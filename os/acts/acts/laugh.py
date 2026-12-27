NEEDS = ("body", "voice")
VOICE = "laughs"


async def laugh(robot, size=1.0, speed=1.0):
    """Throws its head back and shakes with quick little bobs: laughing."""
    await robot.play("laugh", size=size, speed=speed)
