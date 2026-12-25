async def peek(robot, size=1.0, speed=1.0):
    """Cranes up and turns to one side, looks a moment and comes straight back: what's there?"""
    around = {"elbow": 14 * size, "nod": -4 * size}
    await robot.move({"turn": 18.5 * size} | around, {"turn": 21.5 * size} | around, hold=0.4, pace=speed)
