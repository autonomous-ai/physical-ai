import math
import random

from pai_act.motion import SWIFTEST


def swell(t, start, peak, end):
    """A rise and fall with a soft turn at the crest."""
    phase = (t - start) / (peak - start) if t <= peak else (end - t) / (end - peak)
    return 0.5 - 0.5 * math.cos(math.pi * max(0, phase))


async def high_five(robot, size=1.0, speed=1.0):
    """Raises five golden fingers, hangs in the air, then meets your high five in a burst of light."""
    side = random.choice((-1, 1))
    reach = size * random.uniform(0.93, 1.02)
    poses, ring = [], []
    for t in range(101):
        # Crouch, open the hand high, reach forward, spring away.
        wind = swell(t, 0, 11, 26)
        up = swell(t, 11, 42, 95)
        tap = swell(t, 43, 56, 68)
        spring = swell(t, 58, 70, 93)
        pose = dict(turn=side * (11 * wind - 13 * up + 11 * tap),
                    shoulder=-10 * wind + 6 * up + 9 * tap - 9 * spring,
                    elbow=-10 * swell(t, 1, 12, 27) + 29 * swell(t, 12, 43, 99) - 12 * tap + 8 * spring,
                    tilt=side * (20 * up - 18 * swell(t, 44, 58, 74) - 17 * spring),
                    nod=-6 * wind + 10 * up - 11 * swell(t, 46, 58, 71) + 8 * swell(t, 61, 73, 100))

        flash = swell(t, 52, 57, 71)
        gold = swell(t, 0, 44, 100)
        hand = []
        for i in range(32):
            finger = (0.5 + 0.5 * math.cos(5 * math.tau * i / 32)) ** 2
            v = gold * (0.12 + 0.88 * finger) * (1 - flash)
            hand.append((round(245 * (v + flash)), round(118 * v + 239 * flash), round(180 * flash)))
        ring.append(hand)
        poses.append({joint: reach * angle for joint, angle in pose.items()})

    # Stretch the whole score together when one joint needs more travel time.
    seconds_per_frame = max(abs(b[j] - a[j]) / SWIFTEST[j] for a, b in zip(poses, poses[1:]) for j in a)
    step = max(40, math.ceil(1000 * seconds_per_frame), round(57 * random.uniform(0.97, 1.03) / speed))
    move = robot.draw(poses, step)
    robot.light("yellow", frames=ring, step_ms=step, beside=move)
    if hasattr(robot, "say"):
        robot.say(random.choice(("[excited] Up high!", "[playful] High five!")), beside=move)
    await move
