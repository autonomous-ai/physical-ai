# Drawn by eye: laid back, about 92 beats a minute, low and over on one side. Turn and tilt to the same side show the head
# cocked, to opposite sides they cancel: so the tilt alone slides the head across. Each accent, of body and light, is on a whole beat.
import random

from pai_act.flow import Flow, glow

PURPLE, GOLD = (0.55, 0.0, 1.0), (1.0, 0.58, 0.02)


async def music_hiphop(robot, size=1.0, speed=1.0):
    """Hip-hop: bounces low in a tilted lean, moves head and arm by turns, looks over its shoulder, locks three poses, stays cool."""
    s = random.choice((-1, 1))
    much = random.uniform(0.94, 1.0)

    def at(turn, tilt, elbow, nod):
        return {"turn": turn * much * s, "tilt": tilt * much * s, "elbow": elbow, "nod": nod}

    low, middle, high = at(1, 12, -19, 8), at(18, 13, -4, -4), at(-4, -10, 13, 8)
    if random.random() < 0.5:
        low, high = at(-4, -10, -21, 8), at(1, 12, 12, 8)
        pops = [high, middle, low]
    else:
        pops = [low, middle, high]
    cool = at(17, 14, -7, 12)
    body = [
        # Down into the lean, and the bounce in it: low and cocked on the beat, up and straight between.
        (1, at(16, 13, -20, 8)), (1.5, at(11, 0, -10, 3)),
        (2, at(20, 14, -22, 8)), (2.5, at(11, -2, -9, 2)),
        (3, at(15, 11, -18, 7)), (3.5, at(0, 0, -11, 1)),
        (4, at(-17, -13, -23, 8)), (4.3, at(-17, -13, -22, 8)),
        # Taken apart: the head goes over, the arm stays; the arm goes, the head stays; the head again.
        (5, at(-16, 12, -20, 6)), (5.12, at(-16, 12, -20, 6)),
        (6, at(15, 12, -16, 6)), (6.3, at(15, 12, -16, 6)),
        (7, at(14, -12, -17, -5)), (7.3, at(14, -12, -16, -5)),
        # The break: all slow, a look back over the shoulder.
        (8.7, at(-21, -10, -5, 5)), (9.35, at(-20, -8, -2, 7)),
    ]  # fmt: skip
    # Pop and lock: there on the beat, and still for a moment.
    for beat, pose in zip((10, 11, 12), pops):
        body += [(beat, pose), (beat + 0.28, pose)]
    # The cool pose, and one lift of the chin on the last beat.
    body += [(13, cool), (13.6, cool | {"elbow": -10, "nod": 4}), (14, cool | {"elbow": -4, "nod": 14}), (14.6, cool | {"elbow": -7, "nod": 11}), (16, {})]
    light = [(0, glow(PURPLE, 0.4))]
    steps = [(1, PURPLE, 1), (2, GOLD, 0.8), (3, PURPLE, 0.8), (4, GOLD, 1), (5, PURPLE, 0.8), (6, GOLD, 0.8), (7, PURPLE, 1)]
    light += [(beat - 0.3, glow(colour, level), 0.3) for beat, colour, level in steps]
    light.append((7.4, glow(PURPLE, 0.2), 1.2))
    light += [(beat - 0.25, glow(colour, 1), 0.25) for beat, colour in ((10, GOLD), (11, PURPLE), (12, GOLD), (13, PURPLE))]
    light += [(13.7, glow(GOLD, 0.9), 0.3), (14.6, glow("warm", 0.35), 1.4)]
    pace = 0.65 / min(max(speed, 0.9), 1.02)  # quicker, and the motors would miss the beat
    await Flow(body, light, beat=pace, size=min(size, 1.0), follow=0.1).play(robot, "purple", face="open")
