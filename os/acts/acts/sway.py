# Drawn by eye: someone swaying to a slow song only they hear. A swing hangs low in the middle and is high at both ends.
# The face stays on you all the way: as the arm lifts, the head gives way. The shoulder stays where it stands.
import random

from pai_act.flow import Flow, glow

GOLD = (1.0, 0.6, 0.08)


def through(keys, at):
    """Where a joint is between its own (second, degrees): it rests at each."""
    for (a, x), (b, y) in zip(keys, keys[1:]):
        if at < b:
            k = max(0.0, (at - a) / (b - a))
            return x + (y - x) * k * k * (3 - 2 * k)
    return keys[-1][1]


async def sway(robot, size=1.0, speed=1.0):
    """Swings softly from side to side, low through the middle and up at each end, its face on you: calm, content."""
    side = random.choice((-1, 1))
    wide = random.uniform(0.94, 1.0)
    arm = 1 / max(1, size)  # a big one is bigger in the head alone
    # Ends of the swings: 1.35, 3.3, 5.5 (the long one), 7.3 (it dies out). The head comes a little after the arm.
    turn = [(0, 0), (1.35, 15), (3.3, -16), (5.5, 18), (7.3, -9), (8.5, 2), (9.2, 0)]
    elbow = [(0, 0), (0.5, -7), (1.4, 10), (2.3, -17), (3.4, 11), (4.4, -20), (5.6, 13), (6.5, -13), (7.4, 5), (8.3, -5), (9.2, 0)]
    nod = [(0, 0), (0.6, 13), (1.55, 7), (2.45, 14), (3.55, 6), (4.55, 14), (5.75, 5), (6.65, 14), (7.55, 9), (8.4, 9), (9.2, 0)]
    tilt = [(0, 0), (1.5, 11), (3.5, -12), (5.7, 13), (7.5, -8), (8.6, 2), (9.2, 0)]
    end = 9.2

    def shape(at):
        return {
            "turn": through(turn, at) * wide * side,
            "elbow": through(elbow, at) * arm,
            "nod": through(nod, at),
            "tilt": through(tilt, at) * wide * side,
        }

    def swell(at):
        # Bright at the ends of a swing, softer through the middle: the light swings with it.
        return glow(GOLD, 0.45 + 0.5 * (through(elbow, at) + 20) / 33)

    steps = 46
    await Flow(
        body=[*[(end * n / steps, shape(end * n / steps)) for n in range(1, steps)], (end, {})],
        light=[(0, glow("warm", 0.4)), (0.02, lambda now, pixel: swell(now + 0.02)(now, pixel), 0.7), (8.2, glow("warm", 0.4), 1.0)],
        beat=random.uniform(0.98, 1.02) / max(speed, 0.73),  # no slower: one move is at most 13 s on the lamp
        size=size,
        follow=0.0,
    ).play(robot, face="smile")
