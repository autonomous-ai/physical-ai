import random

from pai_act.flow import Flow, breathe, burst, fill, glow, halves, over


async def penguin(robot, size=1.0, speed=1.0):
    """Waddles from foot to foot, orange beak bobbing, then stretches up with a little penguin call."""
    side = random.choice((-1, 1))
    # The bright cheek changes sides as the weight shifts. Keep a little orange bill between them.
    cheeks = halves(breathe("white", 0.2, 1, 3.6), breathe("cyan", 0.25, 0.9, 3.6))

    def face(t, pixel):
        if 14 <= pixel <= 18:
            return (1, 0.26, 0)
        return cheeks(t + (1.8 if (pixel < 16) == (side > 0) else 0), pixel)

    def foot(direction):
        return {"turn": direction * 15, "tilt": direction * 13, "shoulder": -8, "elbow": 3, "nod": 6}

    tall = {"turn": 0, "tilt": 0, "shoulder": 2, "elbow": 15, "nod": 1}
    squat = {"turn": 0, "tilt": -6 * side, "shoulder": -13, "elbow": -11, "nod": 5}
    waddle = Flow(
        body=[
            (1.2, {"shoulder": -10, "elbow": -10, "nod": 4}),
            (2.5, foot(side)), (3.4, tall), (4.3, foot(-side)),
            (5.2, tall), (6.1, foot(side)), (7, tall), (7.9, foot(-side)),
            (9, squat), (9.6, squat),
            (11.6, {"turn": side * 6, "tilt": -side * 9, "shoulder": 13, "elbow": 28, "nod": 10}),
            (13, {"turn": 0, "tilt": 0, "shoulder": 6, "elbow": 9, "nod": -8}),
            (14.5, {}),
        ],
        light=[
            (0, fill("cyan", 1.6)), (1.2, face, 1),
            (8, glow("blue", 0.23), 1.4), (10, over(burst("white", 2, start=16), face), 0.4),
            (12, glow("warm", 0.4), 2.4),
        ],
        beat=random.uniform(0.48, 0.52) / speed, size=size * random.uniform(0.93, 1),
    )
    going = waddle.play(robot, "white")
    await waddle.at(2.4)
    if side > 0:
        robot.say("[playful, bouncy] Wip, wop!")
    else:
        robot.say("[playful, soft] Wup, wup!")
    await waddle.at(10.5)
    if side > 0:
        robot.say("[high, delighted] Honk!")
    else:
        robot.say("[excited] Hrronk!")
    await going
