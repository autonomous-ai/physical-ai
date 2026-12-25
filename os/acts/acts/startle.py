async def startle(robot):
    """Jerks far up and back, freezes, then looks down at what it was: very surprised."""
    await robot.gesture("startle")
