import random


async def wave(robot, size=1.0, speed=1.0):
    """Reaches high and waves from side to side, each sweep a little smaller."""
    reach = min(size, 1.2)
    side = random.choice((-1, 1)) * reach
    high = {"shoulder": 18 * reach, "elbow": 16 * reach, "nod": 3 * reach}
    await robot.move(
        high,
        *({"turn": 18 * side * swing, "tilt": 7 * side * swing}
          for swing in (1, -0.95, 0.9, -0.8, 0.7)),
        {"turn": 0, "tilt": 0, "hold": 0.2},
        hold=0, pace=speed,
    )
