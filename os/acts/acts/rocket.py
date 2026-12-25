import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, run


async def rocket(robot, size=1.0, speed=1.0):
    """Rumbles and shakes on the launch pad, shoots up on a column of fire and banks away in blue."""
    side = random.choice((-1, 1))
    pad = {"shoulder": -25, "elbow": -24, "nod": -12, "sway": 4 * side, "dip": 7, "side": 0.65}
    flight = Flow(
        body=[
            (2, pad | {"dip": 0}),
            (2.6, pad),
            (4.5, pad),
            (5.7, {"shoulder": -26, "elbow": -30, "nod": 12, "sway": 0, "dip": 0}),
            (6, {"elbow": -30, "nod": 14}),
            (9.5, {"shoulder": 19, "elbow": 31, "nod": 17}),
            (11, {"turn": 18 * side, "tilt": -21 * side}),
            (14, {}),
        ],
        light=[
            (0, run("orange", 1.4, back=0.2, way=side)),
            (2, over(breathe("red", 0.45, 1, 1), run("orange", 1.2, way=side))),
            (5, glow("red", 0.3), 0.4),
            (5.8, fill("yellow", 1.6, level=1, back=0.14), 0.2),
            (7.5, burst("white", 2, start=16), 0.2),
            (8.7, fill("cyan", 1.6, back=0.35)),
            (10.5, fill("blue", 2.5, down=True)),
            (13, glow("warm", 0.45)),
        ],
        beat=random.uniform(0.46, 0.50) / speed,
        size=min(size, 1.05),
    )
    going = flight.play(robot, "orange")
    await flight.at(1.8)
    if going.done():
        return
    robot.say("[low, rumbling] Brrrrr...")
    await flight.at(6)
    if going.done():
        return
    if side > 0:
        robot.say("[excited, rising pitch] Fwoooosh!")
    else:
        robot.say("[excited] Vroooom!")
    await going
