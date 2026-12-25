import asyncio

COLOURS = ["purple", "pink", "blue", "cyan", "green", "yellow", "orange", "red", "pink", "purple"]


async def light_show(robot):
    """A light show, for when somebody asks for one: bright party colours, half a minute."""
    for colour in COLOURS:
        robot.light(colour, level=5)
        await asyncio.sleep(3)
