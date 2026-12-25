async def headshake(robot, size=1.0, speed=1.0):
    """Shakes its head from side to side: no."""
    await robot.move(*({"turn": to * size, "nod": -3 * size} for to in (-11, 15, -13, 8)), hold=0, pace=speed)
