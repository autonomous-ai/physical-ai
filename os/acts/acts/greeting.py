# Drawn by eye: somebody comes up to the table, and it is glad at once: it looks at them and smiles, the ring's lower
# curve. The smile opens to the whole ring and it bows its head to them, crisp, down and straight up again, bright all
# the way. Then it smiles at them again, gives a small second nod and goes on looking at them, its head a little cocked.
# The light never dims in the bow, so there is no face here: its lids would shut as the head goes down.
# Nothing goes round the ring. The shoulder never moves; the arm rises once, a little.
import random

from pai_act.flow import PIXELS, Flow, glow


async def greeting(robot, size=1.0, speed=1.0):
    """Smiles at you, bows its head to you once, bright and brisk, smiles again with a small nod and stays with you: hello!"""
    side = random.choice((-1, 1))
    w = random.uniform(-0.05, 0.1)  # how long it smiles before it bows
    s = random.uniform(-0.06, 0.1)  # how long it looks at you before the small nod
    gold = (1.0, 0.72, 0.12)

    def at(elbow, nod, turn=0.0, tilt=0.0):
        return {"elbow": elbow, "nod": nod, "turn": turn * side, "tilt": tilt * side}

    # A mouth's curve along the bottom, corners up. It only stands there.
    def smile(beat, i):
        level = 0.03 + 0.97 * min(1.0, max(0.0, (7.4 - abs(i - PIXELS / 2)) / 1.6))
        return tuple(c * level for c in gold)

    b = 1.35 + w  # the bow
    u = b + 0.42  # its lowest, and straight up again
    n = u + 1.45 + s  # the small nod
    await Flow(
        body=[
            # You: the face comes to yours, no more than a look.
            (0.6, at(1, 7)),
            (b, at(1, 6)),
            # One bow of the head, no rest at the bottom. The head does it; the arm hardly gives.
            (u, at(-4, -14)),
            # Up: the face first, the arm after it.
            (u + 0.55, at(-1, 9)),
            (u + 0.95, at(2, 11)),
            (n, at(2, 10)),
            # And you! Small; coming up it cocks its head, and the turn keeps the face on you.
            (n + 0.28, at(1, 1, -1, 2)),
            (n + 0.75, at(1, 12, -4, 8)),
            # It stays with you: a breath out, a breath in.
            (n + 1.35, at(0, 10, -5, 9)),
            (n + 2.3, at(1, 12, -4, 8)),
            (n + 2.6, at(1, 11, -4, 8)),
            (n + 3.5, {}),
        ],
        light=[
            (0, glow(gold, 0.6)),
            (0.2, smile, 0.35),
            (b - 0.2, glow(gold, 0.95), 0.25),
            (u + 0.7, smile, 0.35),
            (n + 3.1, glow(gold, 0.5), 0.4),
        ],
        beat=random.uniform(0.98, 1.03) / min(max(speed, 0.85), 1.15),
        size=min(size, 1.0),
        follow=0.0,
    ).play(robot, "yellow")
