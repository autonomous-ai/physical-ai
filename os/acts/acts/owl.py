import math
import random

from pai_act.motion import SWIFTEST


def swell(t, start, peak, end):
    """A rise and fall with a soft turn at the crest."""
    phase = (t - start) / (peak - start) if t <= peak else (end - t) / (end - peak)
    return 0.5 - 0.5 * math.cos(math.pi * max(0, phase))


async def owl(robot, size=1.0, speed=1.0):
    """Two amber eyes blink as an owl cocks its head, swivels on its perch and hoots."""
    side = random.choice((-1, 1))
    reach = size * random.uniform(0.93, 1.02)
    poses, ring = [], []
    for t in range(101):
        # The feet turn first. The head watches the old spot a little longer.
        look = swell(t, 6, 25, 57) - swell(t, 42, 70, 96)
        tall = swell(t, 0, 23, 95)
        hoot = swell(t, 12, 20, 30) + swell(t, 60, 70, 83)
        pose = dict(turn=side * 49 * look, shoulder=9 * tall - 6 * hoot,
                    elbow=18 * swell(t, 3, 27, 98) + 8 * hoot,
                    tilt=side * (25 * swell(t, 0, 10, 28) - 24 * swell(t, 68, 82, 100) - 11 * look),
                    nod=-7 * tall + 9 * swell(t, 14, 22, 32) + 8 * swell(t, 62, 72, 86))

        blink = swell(t, 32, 35, 38) + swell(t, 75, 78, 81)
        light = (1 - blink) * (0.74 + 0.26 * hoot)
        eyes = []
        for i in range(32):
            pupil = math.cos(math.pi * (i - side * look) / 16) ** 10
            v = light * pupil * min(1, t / 9, (100 - t) / 15)
            eyes.append((round(245 * v), round(130 * v), round(12 * v)))
        ring.append(eyes)
        poses.append({joint: reach * angle for joint, angle in pose.items()})

    # Stretch the whole score together when one joint needs more travel time.
    seconds_per_frame = max(abs(b[j] - a[j]) / SWIFTEST[j] for a, b in zip(poses, poses[1:]) for j in a)
    step = max(40, math.ceil(1000 * seconds_per_frame), round(73 * random.uniform(0.97, 1.03) / speed))
    move = robot.draw(poses, step)
    robot.light("orange", frames=ring, step_ms=step, beside=move)
    if hasattr(robot, "say"):
        robot.say(random.choice(("[softly] Hoo... hoo?", "[curious] Hoo-hoo?")), beside=move)
    await move
