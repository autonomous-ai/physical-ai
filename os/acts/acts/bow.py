import random

from pai_act.flow import Flow, breathe, burst, fill, over, twinkle


async def bow(robot, size=1.0, speed=1.0):
    """Draws up tall, bows low over a pool of golden light, then rises with a little flourish."""
    side = random.choice((-1, 1))
    low = {"shoulder": 16, "elbow": -23, "nod": -17, "turn": 0, "tilt": 0}
    salute = Flow(
        body=[
            (1.8, {"shoulder": 6, "elbow": 15, "nod": -6, "turn": 11 * side, "tilt": -14 * side}),
            (2.5, {"elbow": 15}),
            (5.5, low),
            (7, low),
            (10.5, {"shoulder": 6, "elbow": 13, "nod": -6, "turn": -11 * side, "tilt": 14 * side}),
            (12.5, {}),
        ],
        light=[
            (0, fill("orange", 1.6, back=0.35)),
            (1.6, over(burst("yellow", 3), twinkle("white", low=0.15)), 0.3),
            (4, breathe("warm", 0.65, 1, 4)),
            (7, twinkle("yellow", low=0.5), 1.5),
            (10, breathe("warm", 0.4, 0.7), 2),
        ],
        beat=random.uniform(0.46, 0.51) / speed,
        size=min(size, 1.05),
    )
    going = salute.play(robot)
    await salute.at(1.6)
    if going.done():
        return
    if side > 0:
        robot.say("[gracious, softly] Ta-daa.")
    else:
        robot.say("[warm, theatrical] Taa-daaa!")
    await going
