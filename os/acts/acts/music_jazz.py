# Half-second beats, swung: the light third of a beat falls at .67, the accents on two and four. The shoulder stays still.
import random

from pai_act.flow import Flow, glow

AMBER, GOLD, BLUE = (1.0, 0.42, 0.0), (1.0, 0.56, 0.06), (0.0, 0.09, 0.8)


def at(turn, tilt, elbow, nod):
    return {"turn": turn, "tilt": tilt, "elbow": elbow, "nod": nod}


async def music_jazz(robot, size=1.0, speed=1.0):
    """A swinging jazz dance: head snaps on two and four, a low slide, a coy look back, three hits and a tilted-hat pose."""
    s = random.choice((-1, 1))
    a, b, c = (random.uniform(0.92, 1.0) for _ in range(3))
    hits = random.choice(((14, 14.67, 16), (14, 15, 15.67)))
    body = [
        # The head cocks to one side on two, to the other on four, wider and lower on six; a light skip after each.
        (1.2, at(-4 * s, -4 * s, 3, 3)),
        (2, at(12 * s * a, 12 * s, -3, -3)), (2.67, at(9 * s, 7 * s, 4, 3)), (3.1, at(6 * s, 4 * s, 5, 4)),
        (4, at(-13 * s * b, -12 * s, -9, -4)), (4.67, at(-9 * s, -7 * s, -3, 2)), (5.1, at(-6 * s, -4 * s, 0, 3)),
        (6, at(12 * s * c, 13 * s, 9, 5)), (6.67, at(7 * s, 8 * s, 4, 1)),
        # Slinks low from one side right across to the other, its face up, rocking against the way it goes.
        (8, at(-19 * s, -10 * s, -20, 4)), (9, at(-9 * s, 8 * s, -24, 1)), (9.67, at(-5 * s, 5 * s, -22, 5)),
        (10.8, at(21 * s, -7 * s, -12, -2)),
        # Turned away; then the chin lifts and comes back over the shoulder.
        (11.3, at(20 * s, -5 * s, -8, -3)), (12.2, at(9 * s, 14 * s, 7, 9)), (13.3, at(6 * s, 12 * s, 11, 12)),
        # Stop time: three hits, each another way.
        (hits[0], at(-6 * s, -7 * s, 2, 2)), (hits[1], at(5 * s, 4 * s, -7, -6)), (hits[2], at(-7 * s, -10 * s, 4, 4)),
        # A slow roll low through the middle, up into the tilted hat.
        (17.3, at(-2 * s, -3 * s, -22, -12)), (18.67, at(17 * s, 12 * s, -3, -10)),
        (19.2, at(16 * s, 14 * s, 6, -8)), (20.2, at(13 * s, 13 * s, 10, -4)), (21.5, {}),
    ]
    light = [(0, glow(BLUE, 0.45)), (0.4, glow(BLUE, 0.6), 0.6)]
    for beat in (1.8, 3.8, 5.8):
        light += [(beat, glow(AMBER, 0.9), 0.25), (beat + 0.95, glow(BLUE, 0.55), 0.5)]
    light += [(9.8, glow(AMBER, 0.6), 1.2), (11.4, glow(GOLD, 0.85), 0.6), (13.2, glow(BLUE, 0.18), 0.2)]
    light += [(hit - 0.15, glow(colour, 0.9), 0.2) for hit, colour in zip(hits, (AMBER, BLUE, GOLD))]
    light += [(16.5, glow(BLUE, 0.6), 0.8), (18.3, glow(AMBER, 0.95), 0.9), (20.2, glow("warm", 0.32), 1.3)]
    await Flow(
        body=body, light=light, beat=0.5 / speed, follow=0.1,
        size=min(size, 1 + (size - 1) * 0.12) / max(1, speed),  # a big or quick one stays on the beat
    ).play(robot, "orange", face="tease")
