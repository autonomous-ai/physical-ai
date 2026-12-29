from pai_act.flow import lit

VOICE = "laughs"


async def laugh(robot, size=1.0, speed=1.0):
    """Throws its head back and shakes with quick little bobs: laughing."""
    await lit(robot, "laugh", "orange", "yellow", size=size, speed=speed)
