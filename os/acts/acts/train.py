import random


async def train(robot, size=1.0, speed=1.0):
    """The signal goes green and the lamp chugs round a bend, gathering speed with a spinning wheel of light."""
    bend = random.uniform(12, 14) * size
    # A signal, the first slow push, then the pistons gather speed.
    poses = [{"turn": -bend, "nod": 9 * size, "elbow": 12 * size, "hold": 0.45}]
    for i, seconds in enumerate((0.8, 0.65, 0.5, 0.4)):
        turn = bend * (2 * i / 3 - 1)
        poses.append({"turn": turn, "shoulder": 8 * size, "elbow": -5 * size, "nod": -3 * size, "seconds": seconds})
        poses.append({"shoulder": -6 * size, "elbow": 9 * size, "nod": 5 * size, "seconds": seconds})
    poses.append({"elbow": 20 * size, "nod": 11 * size, "hold": 0.3})
    rolling = robot.move(*poses, hold=0, pace=speed)
    red, green = [(240, 0, 0)], [(0, 205, 22)]
    # Four bright spokes turn around the headlight.
    wheel = [[(255, 235, 170) if (led - i) % 8 < 3 else (110, 38, 0) for led in range(32)] for i in range(56)]
    robot.light("yellow", frames=[red] * 9 + [green] * 9 + wheel, step_ms=100, beside=rolling)
    await rolling
