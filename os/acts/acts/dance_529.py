import asyncio
import math

from pai_act.motion import JOINTS, STILL

# From the lite brain (lamp-brain-lite, demo/dance.py), without its song.
NEEDS = ("body", "light")
STEP_MS = 77
BEAT = 6  # steps a beat: 130 beats a minute
LOW = {"shoulder": -22, "elbow": -28, "nod": 14}  # the arm goes 360 counts at most without a map of the lamp
MID = {"shoulder": 0, "elbow": 6, "nod": 2}
HIGH = {"shoulder": 16, "elbow": 42, "nod": -17}  # its head goes 200 counts at most without a map
# Its two parts, how many beats each has, and in each: from beat, shape, hip degrees, beats a side,
# how much further the head goes than the face needs, dip.
# A sway of one beat throws the head less than one of two: motors that speed up slowly fall behind more than that.
PARTS = [
    (12, [(0, MID, 0, 1, 0, 0), (1, LOW, 7, 1, 0.6, 3), (7, HIGH, 14, 2, 0.9, 2), (11, MID, 0, 1, 0, 0)]),
    (14, [(0, MID, 0, 1, 0, 0), (1, MID, 7, 1, 0.6, 3), (4, LOW, 14, 2, 0.9, 2), (8, HIGH, 7, 1, 0.6, 3), (13, MID, 0, 1, 0, 0)]),
]
# The whole ring in one colour: red and green side by side make a yellow table.
COLOURS = [("red", (120, 0, 0)), ("green", (0, 120, 10)), ("red", (120, 0, 21)), ("green", (0, 80, 28)), ("red", (120, 16, 0)), ("green", (33, 120, 0))]


async def dance_529(robot):
    """The 529 shake, a quick dance with the whole body: a hip on every beat, the head thrown to the other side, red and green light."""
    turn = 0
    for beats, part in PARTS:
        dancing = robot.draw(steps(part, beats), STEP_MS)
        for pair in range(beats // 2):
            if dancing.done():  # cut, or refused
                break
            colour, pixel = COLOURS[turn % len(COLOURS)]
            robot.light(colour, pixels=[pixel] * 32, beside=dancing if pair == 0 else None)
            turn += 1
            await robot.begins(dancing)
            await asyncio.wait({dancing}, timeout=2 * BEAT * STEP_MS / 1000)
        await dancing
    robot.light("warm")
    await robot.move({"pose": "droop", "hold": 0.8})


def steps(part, beats):
    """The shapes flow into each other over two beats; the hips swell and fade within one."""
    now, hip, more, dip, phase, out = dict.fromkeys(MID, 0.0), 0.0, 0.0, 0.0, 0.0, []
    for i in range(beats * BEAT + 1):
        _, shape, wide, side, extra, dips = [row for row in part if row[0] <= i / BEAT][-1]
        left = beats - i / BEAT
        for joint in now:
            fast = JOINTS[joint][4] * STEP_MS / 1000 * 0.5
            goal = shape[joint] if left > 2 else 0.0
            now[joint] += max(-fast, min(fast, (goal - now[joint]) / BEAT))
            now[joint] *= min(1.0, left)
        hip += max(-10 / BEAT, min(10 / BEAT, (wide if left > 1.5 else 0) - hip))
        more += (extra - more) / BEAT
        dip += ((dips if left > 1.5 else 0) - dip) / BEAT
        phase += math.pi / (side * BEAT)
        swing = math.sin(phase) * min(hip, 7 * side)
        down = math.cos(2 * math.pi * i / BEAT) * dip
        out.append({"turn": swing, "tilt": -swing * (1 + more), "shoulder": now["shoulder"] + down * 0.3,
                    "elbow": now["elbow"] + down, "nod": now["nod"] - down * 0.5})
    out[0] = out[-1] = STILL
    return out
