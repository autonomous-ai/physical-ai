NEEDS = ("body",)


async def sway(robot, size=1.0, speed=1.0):
    """Sways slowly where it stands, down and up, its head tilting from side to side: calm."""
    await robot.play("idle", size=size, speed=speed)
