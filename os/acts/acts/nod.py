NEEDS = ("body",)


async def nod(robot, size=1.0, speed=1.0):
    """Lifts a little, then bows its head and arm once: yes."""
    await robot.play("nod", size=size, speed=speed)
