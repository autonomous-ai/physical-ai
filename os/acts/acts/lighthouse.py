import random

from pai_act.motion import COUNTS, STEP_MS


async def lighthouse(robot, size=1.0, speed=1.0):
    """Stands tall like a lighthouse, sweeping a white beam from side to side through the dark."""
    scale = min(size, 1.08)
    side = random.choice((-1, 1)) * 20 * scale
    poses = [
        {"shoulder": 11 * scale, "elbow": 28 * scale, "nod": -10 * scale, "turn": -side, "seconds": 1},
        {"turn": side, "seconds": 1.6},
        {"turn": -side, "seconds": 1.6},
        {"turn": side, "seconds": 1.6},
    ]
    # Follow the actual turn, including the extra time the arm needs at faster tempos.
    path = robot.library.moves(poses, hold=0, pace=speed)[0]
    stride = (len(path) + 99) // 100
    frames = []
    # The beacon comes round to the viewer at one end of each pass.
    extent = max(1, round(abs(side) * COUNTS))
    for _, _, turn, _, _ in path[::stride]:
        beam = (max(0, turn) / extent) ** 2
        frames.append([(6 + round(237 * beam), 12 + round(218 * beam), 24 + round(158 * beam))])
    sweep = robot.move(*poses, hold=0, pace=speed)
    robot.light("white", frames=frames, step_ms=stride * STEP_MS, beside=sweep)
    await sweep
