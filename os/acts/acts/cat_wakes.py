import random

from pai_act.flow import Flow, breathe, burst, fill, over, run


async def cat_wakes(robot, size=1.0, speed=1.0):
    """Uncurls, reaches along the table and arches up with a sleepy meow and a flick of its head."""
    side = random.choice((-1, 1))
    curl = {"shoulder": -25, "elbow": -28, "nod": -15, "turn": 16 * side, "tilt": 20 * side}
    stretch = {"shoulder": 12, "elbow": -16, "nod": 11, "turn": -6 * side, "tilt": -7 * side}
    cat = Flow(
        body=[
            (2.5, curl),
            (3.4, curl),
            (4.4, {"nod": -3, "tilt": 10 * side, "turn": 12 * side}),
            (6.8, stretch),
            (7.6, stretch),
            (10.9, {"shoulder": 19, "elbow": 30, "nod": -13, "turn": 5 * side, "tilt": 0}),
            (12.4, {"shoulder": 6, "elbow": 22, "nod": 14, "turn": -11 * side, "tilt": 13 * side}),
            (13.5, {"shoulder": 3, "elbow": 15, "nod": 9, "turn": 4 * side, "tilt": -11 * side}),
            (15.8, {}),
        ],
        light=[
            (0, breathe("orange", 0.18, 0.54, 2.8)),
            (3.4, run("yellow", 3.4, width=13, back=0.23, way=side)),
            (6, fill("orange", 1.6, down=True), 0.5),
            (7.6, fill("warm", 3, back=0.12), 0.3),
            (10.8, over(burst("white", 2.2, start=16), run("orange", way=-side)), 0.45),
            (13.5, breathe("warm", 0.34, 0.65), 2),
        ],
        beat=random.uniform(0.45, 0.48) / speed,
        size=size,
    )
    going = cat.play(robot, "warm")
    await cat.at(1.4)
    robot.say("[purring, soft] Prrrr...")
    await cat.at(8.8)
    if random.choice((True, False)):
        robot.say("[sleepy, stretching] Mrrroooow.")
    else:
        robot.say("[sleepy, curious] Mrrrup?")
    await going
