from pai_act.flow import lit


async def nod(robot, size=1.0, speed=1.0):
    """Lifts a little, then bows its head and arm once: yes."""
    await lit(robot, "nod", "green", size=size, speed=speed)
