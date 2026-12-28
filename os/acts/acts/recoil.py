# Mikhail Nilov, Pexels licence, 3.8–10.2 s, read by eye.
# https://www.pexels.com/video/shocked-man-looking-at-the-screen-6962693/
# He pulls away at once, keeps still with his eyes on the screen, then slowly squares up.
import random

from pai_act.flow import Flow, burst, glow

# The jolt speeds up at once and keeps one pace, so it is as quick as the motors are: (share of its time, share of the way).
EVEN = ((0.1, 0.03), (0.2, 0.125), (0.35, 0.3125), (0.5, 0.5), (0.65, 0.6875), (0.8, 0.875), (0.9, 0.97), (1, 1))


async def recoil(robot, size=1.0, speed=1.0):
    """Hops up and back in surprise, its body thrown aside, freezes there staring, then comes back warily."""
    side = random.choice((-1, 1))
    away = {"shoulder": 4, "elbow": 18, "nod": 11, "turn": 18 * side, "tilt": -4 * side}

    jolt = 0.34 * speed * max(1, size)  # the same 0.34 s at any speed: the motors go no faster
    late = jolt - 0.34  # and all after it waits as long as it took more

    def part(share):
        """So much of the way there."""
        return {joint: share * degrees for joint, degrees in away.items()}

    # Up is the way that shows from in front, and the elbow alone takes the head up and back.
    await Flow(
        body=[
            *((jolt * k, part(share)) for k, share in EVEN),
            (jolt + 1.1, away),
            (2.6 + late, part(0.42)),
            (2.85 + late, part(0.72)),
            (3.45 + late, part(0.72)),
            (5.2 + late, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.04, burst("white", 0.8, low=0.7, start=16), 0.08),
            (0.6, glow((0.7, 0.88, 1), 0.45), 0.4),
            (2.62 + late, glow("white", 0.62), 0.12),
            (2.95 + late, glow("warm", 0.4), 2),
        ],
        beat=1 / speed,
        size=size,
        follow=0,
    ).play(robot, "white")
