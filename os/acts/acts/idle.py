async def idle(robot, size=1.0, speed=1.0):
    """A slow, small sway where it stands: calm, nothing going on."""
    await robot.play("idle", size=size, speed=speed)
