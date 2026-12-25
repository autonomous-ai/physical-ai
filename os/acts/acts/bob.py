async def bob(robot, size=1.0, speed=1.0):
    """Two quick dips of its whole body: playful, or keeping time."""
    dips = ((-12, 8), (3, -2), (-9, 6), (2, 0))
    await robot.move(*({"elbow": up * size, "nod": nod * size} for up, nod in dips), hold=0, pace=speed)
