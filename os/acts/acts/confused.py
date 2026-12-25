async def confused(robot, size=1.0, speed=1.0):
    """Tips its head and turns one way, then the other, and stops halfway: puzzled."""
    await robot.move(
        {"tilt": 16 * size, "turn": 17 * size, "elbow": -7 * size, "nod": 6 * size},
        {"tilt": -16 * size, "turn": -15 * size, "elbow": 9 * size, "nod": -4 * size},
        {"tilt": 0, "turn": 6 * size, "elbow": -3 * size, "nod": 0, "hold": 0.2},
        hold=0.7,
        pace=speed,
    )
