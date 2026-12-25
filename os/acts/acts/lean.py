async def lean(robot, size=1.0, speed=1.0):
    """Leans in toward them with its face kept up, holds a moment and eases back: close, I'm with you."""
    await robot.move({"shoulder": 14 * size, "elbow": -8 * size, "nod": 6 * size}, hold=1.4, pace=speed)
