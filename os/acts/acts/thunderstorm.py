import math
import random

from pai_act.motion import SWIFTEST


def swell(t, start, peak, end):
    """A rise and fall with a soft turn at the crest."""
    phase = (t - start) / (peak - start) if t <= peak else (end - t) / (end - peak)
    return 0.5 - 0.5 * math.cos(math.pi * max(0, phase))


async def thunderstorm(robot, size=1.0, speed=1.0):
    """Storm clouds roll in. Two forks of lightning make the lamp duck and shiver before the rain fades."""
    side = random.choice((-1, 1))
    reach = size * random.uniform(0.93, 1.02)
    poses, ring = [], []
    for t in range(101):
        # A low roll crosses the sky, a distant strike, then a close one.
        roll = math.sin(math.tau * t / 87) * swell(t, 0, 45, 100)
        hit = 0.55 * swell(t, 19, 31, 50) + swell(t, 50, 64, 98)
        shiver = math.sin(math.tau * (t - 60) / 14) * swell(t, 56, 68, 95)
        pose = dict(turn=side * (18 * roll - 6 * hit), shoulder=6 * roll - 13 * hit,
                    elbow=8 * swell(t, 0, 14, 29) - 22 * hit + 2 * shiver,
                    tilt=side * (-15 * roll + 16 * hit + 5 * shiver),
                    nod=15 * swell(t, 2, 15, 34) + 14 * swell(t, 31, 46, 60) - 10 * hit + 3 * shiver)

        bolt = 0.7 * swell(t, 16, 19, 25) + swell(t, 48, 51, 57) + 0.88 * swell(t, 58, 60, 66)
        rain = swell(t, 0, 47, 100)
        sky = []
        for i in range(32):
            cloud = 0.5 + 0.5 * math.sin(math.tau * (i / 32 - side * t / 42))
            blue = rain * (0.32 + 0.68 * cloud) * (1 - bolt)
            sky.append((round(15 * blue + 230 * bolt), round(55 * blue + 245 * bolt),
                        round(197 * blue + 255 * bolt)))
        ring.append(sky)
        poses.append({joint: reach * angle for joint, angle in pose.items()})

    # Stretch the whole score together when one joint needs more travel time.
    seconds_per_frame = max(abs(b[j] - a[j]) / SWIFTEST[j] for a, b in zip(poses, poses[1:]) for j in a)
    step = max(40, math.ceil(1000 * seconds_per_frame), round(69 * random.uniform(0.97, 1.03) / speed))
    move = robot.draw(poses, step)
    robot.light("blue", frames=ring, step_ms=step, beside=move)
    if hasattr(robot, "say"):
        robot.say(random.choice(("[whispers] Rrrrrumble...", "[gasps] Oh... thunder!")), beside=move)
    await move
