NEEDS = ("body",)


async def shock(robot, size=1.0, speed=1.0):
    """Jerks back with its head up, then ducks low and stays there a moment: startled."""
    await robot.play("shock", size=size, speed=speed)
