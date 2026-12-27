NEEDS = ("body",)


async def confused(robot, size=1.0, speed=1.0):
    """Tips its head to one side and the other, lifting and dipping it: puzzled."""
    await robot.play("confused", size=size, speed=speed)
