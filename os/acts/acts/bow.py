import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, twinkle


async def bow(robot, size=1.0, speed=1.0):
    """Draws up tall, bows low over a pool of golden light, then rises with a little flourish."""
    side = random.choice((-1, 1))
    tall = {"shoulder": 19, "elbow": 29, "nod": 2, "turn": 10 * side, "tilt": -12 * side}
    low = {"shoulder": 16, "elbow": -23, "nod": -17, "turn": 0, "tilt": 0}
    salute = Flow(
        body=[
            (2, tall),
            (2.8, tall),
            (6.4, low),
            (7.8, low),
            (11.4, tall | {"turn": -10 * side, "tilt": 12 * side}),
            (13.6, {}),
        ],
        light=[
            (0, fill("warm", 2, level=1, back=0.35)),
            (2, over(burst("yellow", 2), twinkle("white", low=0.15)), 0.25),
            (3.4, glow("orange", 0.22), 2.8),
            (7.8, fill("warm", 2.7, level=1, back=0.25), 0.5),
            (10.4, over(glow("warm"), burst("white", 1.8)), 0.5),
            (11.6, breathe("warm", 0.4, 0.7), 2),
        ],
        beat=random.uniform(0.48, 0.52) / speed,
        size=min(size, 1.05),
    )
    going = salute.play(robot)
    await salute.at(2.2)
    if going.done():
        return
    if side > 0:
        robot.say("[gracious, softly] Ta-daa.")
    else:
        robot.say("[warm, theatrical] Taa-daaa!")
    await going
