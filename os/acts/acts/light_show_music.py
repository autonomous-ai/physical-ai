import asyncio

COLOURS = ["purple", "blue", "pink", "orange", "cyan", "purple", "red", "warm"]


async def light_show_music(robot):
    """A light show beside a song, for when somebody asks for one: rich colours that breathe slowly, under a minute."""
    for colour in COLOURS:
        robot.light(colour, level=4, pattern={"kind": "breathe", "period_ms": 6_000, "low": 2})
        await asyncio.sleep(6)
