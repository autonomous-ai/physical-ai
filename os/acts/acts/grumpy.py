import random

from pai_act.flow import Flow, breathe, burst, fill, over


async def grumpy(robot, size=1.0, speed=1.0):
    """Flushes red, huffs and turns away, sneaks a look back, then pointedly turns away again."""
    away = random.choice((-1, 1))
    glower = {"turn": -7 * away, "tilt": 13 * away, "shoulder": 9, "elbow": -6, "nod": -15}
    snub = {"turn": 21 * away, "tilt": -14 * away, "shoulder": -17, "elbow": -17, "nod": -10}
    # Keep the shoulders hunched on the look back, as if nobody will notice.
    peek = {"turn": -4 * away, "tilt": 6 * away, "elbow": -8, "nod": 7}
    cheeks = over(breathe("red", 0.55, 1, 2.6), burst((1, 0.17, 0), start=16))
    sulk = Flow(
        body=[
            (1.5, glower),
            (2.3, glower),
            (3.7, {"turn": 5 * away, "tilt": 0, "shoulder": -4, "elbow": 11, "nod": 9}),
            (5.5, snub),
            (6.7, snub),
            (8.1, peek),
            (8.6, peek),
            (10.1, snub),
            (11.3, {"nod": -16, "shoulder": -23, "elbow": -25}),
            (13.7, {}),
        ],
        light=[
            (0, fill("red", 1.7, back=0.28)),
            (3.4, cheeks, 0.3),
            (5, breathe("red", 0.33, 0.95), 1),
            (6.9, fill("orange", 1.6, back=0.32), 0.5),
            (8.7, cheeks, 0.35),
            (10.4, breathe("red", 0.3, 0.68), 0.8),
            (11.8, breathe("warm", 0.36, 0.67), 1.9),
        ],
        beat=random.uniform(0.45, 0.5) / speed,
        size=size,
    )
    going = sulk.play(robot, "red")
    await sulk.at(1.1)
    if going.done():
        return
    robot.say("[grumbling, low] Grrrr.")
    await sulk.at(3.7)
    if going.done():
        return
    robot.say("[indignant] Hmph!")
    await sulk.at(8.9)
    if going.done():
        return
    robot.say("[stubborn, quieter] Hmpf.")
    await going
