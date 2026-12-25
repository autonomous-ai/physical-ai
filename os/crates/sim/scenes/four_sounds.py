import asyncio


async def four_sounds(robot):
    """Nods four times, with a small sound of its own at each."""
    nod = robot.gesture("nod")
    await asyncio.gather(nod, robot.say("[sleepy, soft] Mrrrow?", beside=nod))
    nod = robot.gesture("nod")
    await asyncio.gather(nod, robot.say("[purring] Prrr.", beside=nod))
    nod = robot.gesture("nod")
    await asyncio.gather(nod, robot.say("[curious] Mew?", beside=nod))
    nod = robot.gesture("nod")
    await asyncio.gather(nod, robot.say("[happy] Mrrp!", beside=nod))
