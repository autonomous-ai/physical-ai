import asyncio

UP = {"elbow": 6, "nod": 6}  # degrees: a small bob


async def four_sounds(robot):
    """Bobs four times, with a small sound of its own at each."""
    bob = robot.move(UP, {}, hold=0)
    await asyncio.gather(bob, robot.say("[sleepy, soft] Mrrrow?", beside=bob))
    bob = robot.move(UP, {}, hold=0)
    await asyncio.gather(bob, robot.say("[purring] Prrr.", beside=bob))
    bob = robot.move(UP, {}, hold=0)
    await asyncio.gather(bob, robot.say("[curious] Mew?", beside=bob))
    bob = robot.move(UP, {}, hold=0)
    await asyncio.gather(bob, robot.say("[happy] Mrrp!", beside=bob))
