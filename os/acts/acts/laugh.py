VOICE = "laughs"


async def laugh(robot, size=1.0, speed=1.0):
    """Bobs up and down with its head thrown askew, each bob smaller than the last: laughing."""
    bobs = ((16, 0), (5, -10), (15, 0), (5, -9), (13, 0), (5, -7), (10, 0), (5, -4))
    aside = {"tilt": 7 * size, "turn": 5 * size}
    await robot.move(*({"elbow": up * size, "nod": nod * size} | aside for up, nod in bobs), hold=0, pace=speed)
