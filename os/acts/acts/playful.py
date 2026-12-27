NEEDS = ("body",)


async def playful(robot, size=1.0, speed=1.0):
    """Swings from side to side, its head tilting with it: in the mood to play."""
    await robot.play("playful", size=size, speed=speed)
