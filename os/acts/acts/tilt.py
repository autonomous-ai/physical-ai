async def tilt(robot, size=1.0, speed=1.0):
    """Tips its head to one side, coming down a little, and holds it: listening, or not quite sure."""
    await robot.move({"tilt": 18 * size, "turn": 15 * size, "elbow": -9 * size, "nod": 7 * size}, hold=1.2, pace=speed)
