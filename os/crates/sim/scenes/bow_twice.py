async def bow_twice(robot):
    """Bows two times, slowly, as at the end of a show."""
    await robot.play("nod")
    await robot.play("nod")
