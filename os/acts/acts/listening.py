# Learned from: https://www.pexels.com/video/man-listening-to-a-person-talking-7953526/, seconds 0 to 10, Pexels licence (free
# to use). Ten seconds, and he hardly stirs: a little forward, his face to whoever talks, his eyes on them. The stillness says it.
import random

from pai_act.flow import Flow


async def listening(robot, size=1.0, speed=1.0):
    """Leans in, cocks its head at you and holds still, then one small nod: I'm listening."""
    side = random.choice((-1, 1))
    # The turn goes against the tilt: the head is cocked and still faces you. The same way, it would look past you.
    ear = {"shoulder": 13, "elbow": 6, "nod": 14, "tilt": 16 * side, "turn": -20 * side}
    nod = 1.0 + random.choice((1.4, 1.8))
    await Flow(
        body=[(1.0, ear), (nod, ear), (nod + 0.35, ear | {"nod": 4}), (nod + 0.75, ear), (nod + 1.3, ear), (nod + 2.3, {})],
        beat=1.0 / speed,
        size=size,
        follow=0.3,
    ).play(robot)
