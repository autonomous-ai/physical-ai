# Drawn by eye. It is a little sunk and dim before it begins; the arm slowly grows while the face stays level, so the chest fills and
# the head doesn't perk up, and a muted light creeps only two thirds up the ring. Letting go is quick at first and ever slower, the
# head last and aside; it stays there, spent, and goes home late and dim.
import math
import random

from pai_act.flow import Flow

VOICE = "sighs"
AMBER = (1, 0.42, 0.04)


async def sigh(robot, size=1.0, speed=1.0):
    """Already a little low, it fills its chest with one heavy breath, holds it, lets it go in one long sag that starts quickly and slows, and stays there, spent."""
    side = -1  # it mostly rests turned a little this way: further on is away from you
    arm = 1 / max(1, size)
    full = 2.8  # the chest is full
    go = full + 0.4 + random.uniform(0, 0.07)  # it lets go
    out = go + 4.0  # all out
    home = out + 2.0  # only now it goes home
    top = 0.62  # how far up the ring the breath comes
    left = 0.14  # the light that stays

    def pose(elbow, nod, turn=0, lean=0):
        return {"elbow": elbow * arm, "nod": nod * arm, "turn": turn * arm * side, "tilt": lean * arm * side}

    def ease(x):
        return (1 - math.cos(math.pi * min(1, max(0, x)))) / 2

    def ring(beat, i):
        if beat < 1.0:
            level = 0.3 - 0.2 * ease(beat / 0.5)
        elif beat < go:
            level = 0.1 + (top - 0.1) * ease((beat - 1.0) / (full - 1.0))
        else:
            level = left + (top - left) * (1 - min(1, (beat - go) / (out - go))) ** 2
        height = (1 + math.cos(math.tau * i / 32)) / 2  # 1 at the top of the ring, 0 at its foot
        k = min(1, max(0, (level * 1.2 - height) / 0.2))
        return tuple(0.17 * k * c for c in AMBER)

    await Flow(
        body=[
            (0.6, pose(-11, -4)),
            (1.0, pose(-11, -4)),
            (full, pose(6, -1)),
            (go, pose(6, -1)),
            # Out: the arm drops, the face stays level; the rest trails off, and the head goes last, aside.
            (go + 1.0, pose(-10, 3, 1, 1)),
            (go + 2.2, pose(-19, 3, 5, 4)),
            (out, pose(-24, -3, 12, 8)),
            (home, pose(-24, -3, 12, 8)),
            (home + 2.4, {}),
        ],
        light=[(0, ring)],
        beat=random.uniform(0.98, 1.02) / max(speed, 0.93),  # no slower: the body needs time to stand up first
        size=size,
        follow=0.1,
    ).play(robot, "warm")
