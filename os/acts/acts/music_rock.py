# 130 beats a minute, every key and every light on the beat: down on one, up on two. A plain bang, never as deep as a laugh;
# hips and head slash to the same side, and the stage lamps change with each bang. The shoulder never moves.
import random

from pai_act.flow import Flow, burst, glow, over, run

RED, HOT = (1.0, 0.02, 0.0), (1.0, 0.9, 0.75)
STAGE = ((0.55, 0.0, 1.0), (0.0, 0.25, 1.0), (1.0, 0.45, 0.0))


async def music_rock(robot, size=1.0, speed=1.0):
    """Hard rock: bangs its head on the beat under stage lamps, a power pose, a windmill, wild throws, one last chord."""
    side = random.choice((-1, 1))
    pace = min(speed, 1.25)  # the light keeps under 3 changes a second
    much = random.uniform(0.95, 1.0)
    a, b, c = random.sample(STAGE, 3)

    def at(turn, nod, elbow, tilt):
        return {"turn": turn * side * much, "nod": nod * much, "elbow": elbow * much, "tilt": tilt * side * 0.8}

    # What the ring shows from each beat on: white as the head hits, a stage lamp as it comes up.
    lamps = [
        (1, RED), (2, HOT), (3, a), (4, HOT), (5, RED), (6, HOT), (7, b), (8, HOT), (9, RED),
        (14, c), (15, RED), (16, a), (17, HOT), (18, b), (19, RED),
    ]
    await Flow(
        body=[
            (1, at(-10, 11, 7, -12)),
            # Four bangs, one on every other beat, each a slash from high on one side to low on the other: two and two.
            (2, at(11, -6, -9, 13)), (3, at(-12, 11, 7, -12)), (4, at(11, -5, -11, 14)), (5, at(12, 12, 7, 12)),
            (6, at(-11, -6, -10, -13)), (7, at(12, 12, 5, 12)), (8, at(-11, -8, -13, -14)),
            # The break: thrown open, and for a beat all of it stops.
            (9.4, at(18, 14, 11, 12)), (10.6, at(15, 12, 10, 13)),
            # Windmill: over the side, under, round and up.
            (12, at(12, -4, -12, 13)), (13, at(-3, -10, -18, 0)), (14, at(-14, 2, -6, -13)),
            # Wild: a throw on every beat, high and low, to both sides.
            (15, at(-10, 14, 9, -12)), (16, at(12, -2, -9, 14)), (17, at(12, 14, 9, 12)), (18, at(-11, -5, -10, -14)),
            # The last chord: reared up and left ringing.
            (19.2, at(-18, 15, 11, -12)), (20.6, at(-14, 11, 10, -9)),
            (22.4, {}),
        ],
        light=[
            (0, glow(RED, 0.8)),
            *((beat - 0.25, glow(colour), 0.3) for beat, colour in lamps if beat < 11),
            (10.8, over(glow(RED, 0.65), run(HOT, beats=3, width=11, back=0.0, way=side)), 0.4),
            *((beat - 0.25, glow(colour), 0.3) for beat, colour in lamps if beat > 11),
            (19.3, burst(HOT, beats=3, low=0.3), 0.2), (21, glow("warm", 0.35), 1.2),
        ],
        beat=0.46 / pace, size=min(size, 1.03) / max(1, pace) ** 1.6, follow=0.1,
    ).play(robot, "red", face="open")
