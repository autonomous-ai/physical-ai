import math
import random

from pai_act.motion import SWIFTEST


def swell(t, start, peak, end):
    """A rise and fall with a soft turn at the crest."""
    phase = (t - start) / (peak - start) if t <= peak else (end - t) / (end - peak)
    return 0.5 - 0.5 * math.cos(math.pi * max(0, phase))


async def tug(robot, size=1.0, speed=1.0):
    """Reaches for a rope, hauls twice and rocks back as it gives. A strand of gold slips round the rim."""
    side = random.choice((-1, 1))
    reach = size * random.uniform(0.93, 1.02)
    poses, ring = [], []
    for t in range(101):
        # Take up the slack, lose ground, brace and haul it all the way back.
        reach_out = swell(t, 0, 15, 33) + swell(t, 32, 49, 66)
        heave = swell(t, 15, 31, 50) + 1.2 * swell(t, 50, 69, 92)
        snap = swell(t, 68, 82, 100)
        pose = dict(turn=side * (11 * reach_out - 14 * heave + 6 * snap),
                    shoulder=11 * reach_out - 10 * heave + 5 * snap,
                    elbow=-10 * reach_out + 10 * swell(t, 17, 33, 52) + 14 * swell(t, 52, 71, 96),
                    tilt=side * (15 * heave - 9 * reach_out - 10 * snap),
                    nod=9 * reach_out - 10 * swell(t, 19, 35, 49) - 12 * swell(t, 54, 72, 88) + 6 * snap)

        rope = []
        for i in range(32):
            twist = math.cos(math.tau * (i / 8 - side * (heave - reach_out)))
            v = (0.54 + 0.44 * twist) * (0.35 + 0.52 * heave) * min(1, t / 10, (100 - t) / 20)
            rope.append((round(245 * v), round((75 + 58 * heave) * v), round(18 * v)))
        ring.append(rope)
        poses.append({joint: reach * angle for joint, angle in pose.items()})

    # Stretch the whole score together when one joint needs more travel time.
    seconds_per_frame = max(abs(b[j] - a[j]) / SWIFTEST[j] for a, b in zip(poses, poses[1:]) for j in a)
    step = max(40, math.ceil(1000 * seconds_per_frame), round(68 * random.uniform(0.97, 1.03) / speed))
    move = robot.draw(poses, step)
    robot.light("orange", frames=ring, step_ms=step, beside=move)
    if hasattr(robot, "say"):
        robot.say(random.choice(("[strained] Heave... ho!", "[grunts] Hup... heave!")), beside=move)
    await move
