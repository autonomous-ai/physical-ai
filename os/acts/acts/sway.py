async def sway(robot, size=1.0, speed=1.0):
    """Sways slowly where it stands, down and up and to one side: calm."""
    await robot.play("idle", size=size, speed=speed)
