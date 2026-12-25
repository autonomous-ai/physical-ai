import random

from pai_act.flow import LEAN, TALL, Flow, burst, glow, run


async def photo(robot, size=1.0, speed=1.0):
    """Frames a pretend portrait, snaps it twice with a white flash, then lifts up proudly in gold."""
    side = random.choice((-1, 1))
    focus = LEAN | {"turn": 0, "tilt": 0}
    portrait = LEAN | {"tilt": 26 * side}
    white = glow((1, 1, 1))
    shutter = Flow(
        body=[
            (1.6, {"shoulder": -10, "elbow": -8, "turn": 15 * side, "tilt": -12 * side}),
            (3.5, focus), (4.3, focus),
            (5.5, {"shoulder": 6, "elbow": 12, "nod": 8}),
            (7, portrait), (8.3, portrait),
            (9.8, {"shoulder": 0, "elbow": 14, "nod": 10, "tilt": 4 * side}),
            (11.8, TALL | {"nod": 10, "tilt": -10 * side}),
            (12.7, {"nod": 6}), (15, {}),
        ],
        light=[
            (0, run("cyan", 2, way=side)), (2.2, glow("green", 0.35), 1),
            (3.85, white, 0.15), (4.4, glow("off"), 0.16),
            (4.9, run("cyan", 1.7, way=-side), 0.6), (6.6, glow("green", 0.35), 0.5),
            (7.85, white, 0.15), (8.4, glow("off"), 0.16),
            (9.3, burst("yellow", 4), 1), (10.6, glow("yellow", 0.95), 1.2),
            (12.3, glow("warm", 0.4), 2.7),
        ],
        beat=random.uniform(0.45, 0.49) / speed, size=size * random.uniform(0.95, 1),
    )
    going = shutter.play(robot, "white")
    await shutter.at(2)
    if side > 0:
        robot.say("[playful, smiling] Cheese!")
    else:
        robot.say("[bright, playful] Smile!")
    await shutter.at(4)
    robot.say("[sharp camera shutter] Ka-chick!")
    await shutter.at(8)
    robot.say("[camera shutter, crisp] Ka-click!")
    await going
