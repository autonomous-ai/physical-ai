import math
import random


async def copy_me(robot, size=1.0, speed=1.0):
    """Plays high and low, looks up in green for your turn, then repeats so you can copy along."""
    side = random.choice((-1, 1))
    reach = min(1, size * random.uniform(0.9, 1.04))
    step = min(138, max(round(random.uniform(90, 100) / speed), math.ceil(88 * reach), 40))
    poses, lights = [], []
    for i in range(73):
        # Two notes, high on one side and low on the other. Lean in and leave a turn to answer.
        high = note(i, 0, 10, 12, 28)
        low = note(i, 12, 28, 30, 45)
        invite = note(i, 30, 45, 58, 71)
        look = note(i, 34, 48, 58, 72)
        poses.append({
            "shoulder": reach * (13 * high - 18 * low + 10 * invite),
            "elbow": reach * (24 * high - 18 * low + 4 * invite),
            "nod": reach * (6 * high - 13 * low + 17 * look),
            "turn": side * reach * 17 * (high - low),
            "tilt": -side * reach * (23 * (note(i, 2, 12, 14, 30) - note(i, 14, 30, 32, 46)) - 12 * look),
        })
        # The two coloured halves answer each other. A mint-green circle is the player's turn.
        ring = []
        for pixel in range(32):
            wave = side * math.sin(math.tau * pixel / 32)
            pink = high * (0.65 + 0.35 * wave)
            sky = low * (0.65 - 0.35 * wave)
            mint = invite * (0.8 + 0.2 * math.cos(math.tau * (pixel / 32 - i / 20)))
            ring.append((round(98 + 145 * pink - 78 * sky - 72 * mint),
                         round(52 - 34 * pink + 73 * sky + 158 * mint),
                         round(138 * pink + 251 * sky + 115 * mint)))
        lights.append(ring)

    # Repeat the very same pattern so the second time they can join in.
    for _ in range(2):
        showing = robot.draw(poses, step)
        robot.light("cyan", frames=lights, step_ms=step, beside=showing)
        if side > 0:
            robot.say("[playful, singsong] Dee, dum!", beside=showing)
        else:
            robot.say("[playful, singsong] Beep, boop!", beside=showing)
        await showing


def note(i, start, peak, leave, end):
    t = max(0, min(1, (i - start) / (peak - start), (end - i) / (end - leave)))
    return t * t * (3 - 2 * t)
