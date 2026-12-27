# Learned from: https://commons.wikimedia.org/wiki/File:Moon_jellyfish_at_National_Aquarium.webm
# Seconds 0–10, Sdkb, CC BY-SA 4.0. The arm's rise and fall is the bell's; the light is the sea it swims in.
import math
import random


def drift(t, way, width, pace):
    # The sea at night: a wave comes up both sides from the foot of the ring, slower and slower, rests, and draws back
    # longer than it came. No two are as high, and the highest is there as the arm is, at 35 s.
    waves = ((0, 10.4, 0.42), (10.4, 10.4, 0.64), (20.8, 9.8, 0.5), (30.6, 11.4, 0.88), (42, 6.5, 0.3))
    begun, lasts, high = next(wave for wave in reversed(waves) if t >= wave[0])
    at = min(1, (t - begun) / lasts)
    up = math.sin(math.pi / 2 * min(1, at / 0.36)) if at < 0.42 else (1 + math.cos(math.pi * (at - 0.42) / 0.58)) / 2
    top = 0.10 + high * up
    dawn = min(1, t / 3)
    # The last wave draws back first, and only then a small warm light comes, so blue and warm never mix.
    dusk = (1 - math.cos(math.pi * max(0, min(1, (t - 45) / 4.5)))) / 2
    pixels = []
    for i in range(32):
        angle = math.tau * i / 32
        height = (1 + math.cos(angle)) / 2
        # The water leans a little to one side and back, as in a bowl somebody carries.
        edge = top + 0.05 * pace * math.sin(angle) * way * math.sin(math.tau * t / 13)
        deep = 1 / (1 + math.exp((height - edge) * 13 / width))
        foam = math.exp(-(((height - edge) * 8 / width) ** 2)) * up
        shine = 0.94 + 0.06 * math.sin(i * 0.9 + t * 0.8)
        sea = [(c * (0.16 + 0.62 * height) * deep + f * foam * 0.66) * shine for c, f in zip((4, 62, 120), (70, 118, 112))]
        night = (1, 2, 9 * (1 - max(0, min(1, (t - 44) / 3)) * 0.8))
        pixels.append(tuple(round((max(a, b) * dawn) * (1 - dusk) + ember * dusk) for a, b, ember in zip(sea, night, (13, 7, 1))))
    return pixels


def float_up(t, way, height):
    # Half a turn of the bell per breath. The base leads, the chin trails the arm.
    phase = math.pi * t / 10

    def rise(delay):
        return math.sin(phase - delay * math.sin(phase)) ** 2

    return {
        "turn": way * math.sin(phase),
        "shoulder": height * 0.62 * rise(0.04),
        "elbow": height * rise(0.09),
        "nod": height * 0.58 * rise(0.16),
    }


async def light_show_calm(robot, size=1.0, speed=1.0):
    """Lets slow blue waves come up the ring and draw back for fifty seconds, one high in the middle, down to an ember."""
    way = random.choice((-1, 1))
    width = max(0.5, min(1.5, size))
    pace = max(0.5, min(1.5, speed))
    scale = min(1.15, size)
    # The fourth breath crests at 35 seconds. Let the last one sink below standing.
    for part, (turn, height) in enumerate([(7, -7), (-10, 9), (12, -9), (-15, 23), (8, -8)]):
        poses = [float_up(i / 10, way * turn * scale, height * scale) for i in range(101)]
        frames = [drift(part * 10 + i / 10, way, width, pace) for i in range(101)]
        going = robot.draw(poses, step_ms=100)
        robot.light("blue" if part < 4 else "warm", frames=frames, step_ms=100, beside=going)
        await going
