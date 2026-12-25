import asyncio


async def light_show_calm(robot):
    """A calm light show, for when somebody asks for one: colours that breathe slowly, from cool to warm, under a minute."""
    for colour in ["blue", "cyan", "green", "purple", "warm"]:
        robot.light(colour, level=3, pattern={"kind": "breathe", "period_ms": 10_000, "low": 1})
        await asyncio.sleep(10)
