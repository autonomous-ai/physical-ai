import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, twinkle


async def well_done(robot, size=1.0, speed=1.0):
    """Draws up proudly, gives two emphatic nods of approval and crowns the last with gold sparks."""
    side = random.choice((-1, 1))
    proud = {"turn": -7 * side, "tilt": 8 * side, "shoulder": 8, "elbow": 19, "nod": 11}
    praise = Flow(
        body=[
            (1.4, {"turn": 5 * side, "tilt": -7 * side, "shoulder": -6, "elbow": -9, "nod": -4}),
            (3.3, proud),
            (4.1, proud),
            (5.4, {"turn": 0, "tilt": 0, "shoulder": 8, "elbow": 1, "nod": -15}),
            (6.6, {"turn": 6 * side, "tilt": -7 * side, "shoulder": 7, "elbow": 16, "nod": 10}),
            (7.7, {"turn": 4 * side, "tilt": -5 * side, "shoulder": 8, "elbow": 3, "nod": -9}),
            (9.4, {"turn": -8 * side, "tilt": 13 * side, "shoulder": 11, "elbow": 26, "nod": 14}),
            (10.3, {"tilt": 10 * side, "nod": 11}),
            (12.5, {}),
        ],
        light=[
            (0, fill("warm", 3, back=0.23)),
            (4.8, burst("yellow", 2, start=16), 0.4),
            (7.2, fill("orange", 1.6), 0.35),
            (9, over(burst("yellow", 2.5), twinkle("white", low=0.18, beats=1.7)), 0.3),
            (10.7, breathe("warm", 0.42, 0.7), 0.7),
            (11.7, glow("warm", 0.32)),
        ],
        beat=random.uniform(0.43, 0.47) / speed,
        size=size * random.uniform(0.93, 1.04),
    )
    going = praise.play(robot, "yellow")
    if random.choice((True, False)):
        await praise.at(4.9)
        if going.done():
            return
        robot.say("[impressed] Ooh!")
    await praise.at(9.4)
    if going.done():
        return
    robot.say("[proud] Bravo!")
    await going
