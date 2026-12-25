import math
import random

from pai_act.motion import SWIFTEST


def swell(t, start, peak, end):
    """A rise and fall with a soft turn at the crest."""
    phase = (t - start) / (peak - start) if t <= peak else (end - t) / (end - peak)
    return 0.5 - 0.5 * math.cos(math.pi * max(0, phase))


async def lonely(robot, size=1.0, speed=1.0):
    """Searches both sides for company, then curls around one last blue light."""
    side = random.choice((-1, 1))
    reach = size * random.uniform(0.93, 1.02)
    poses, ring = [], []
    for t in range(101):
        # Look out hopefully on each side. The neck sinks last.
        first = swell(t, 0, 16, 37)
        second = swell(t, 24, 43, 67)
        fold = swell(t, 51, 79, 100)
        pose = dict(turn=side * (23 * first - 26 * second + 8 * fold),
                    shoulder=6 * first + 9 * second - 15 * fold,
                    elbow=10 * swell(t, 3, 18, 39) + 14 * swell(t, 27, 45, 64) - 23 * swell(t, 53, 81, 100),
                    tilt=side * (-14 * first + 18 * second - 17 * swell(t, 56, 80, 100)),
                    nod=8 * first + 11 * second - 20 * swell(t, 55, 80, 100))

        # Two pools of blue pull apart. One fades, the other becomes a pinpoint.
        width = 2 + 6 * swell(t, 0, 43, 80)
        glow = swell(t, 0, 34, 100)
        dots = []
        for i in range(32):
            a = math.tau * (i - 16) / 32
            near = math.exp(8 * (math.cos(a - width / 4) - 1))
            far = math.exp(8 * (math.cos(a + width / 4) - 1))
            v = glow * max(near, far * (1 - fold))
            dots.append((round(8 * v), round(108 * v), round(250 * v)))
        ring.append(dots)
        poses.append({joint: reach * angle for joint, angle in pose.items()})

    # Stretch the whole score together when one joint needs more travel time.
    seconds_per_frame = max(abs(b[j] - a[j]) / SWIFTEST[j] for a, b in zip(poses, poses[1:]) for j in a)
    step = max(40, math.ceil(1000 * seconds_per_frame), round(76 * random.uniform(0.97, 1.03) / speed))
    move = robot.draw(poses, step)
    robot.light("blue", frames=ring, step_ms=step, beside=move)
    if hasattr(robot, "say"):
        robot.say(random.choice(("[whispers] Hello...?", "[softly, sad] Anybody...?")), beside=move)
    await move
