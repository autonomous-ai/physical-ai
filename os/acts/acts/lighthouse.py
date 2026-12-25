import random

from pai_act.flow import Flow, breathe, burst, fill, over, run


async def lighthouse(robot, size=1.0, speed=1.0):
    """Rises out of the blue and sweeps a white beacon across the water, sounding a low foghorn."""
    side = random.choice((-1, 1))
    tower = {"turn": -20 * side, "tilt": 7 * side, "shoulder": 11, "elbow": 28, "nod": -11}
    across = {"turn": 20 * side, "tilt": -7 * side, "shoulder": 14, "elbow": 30, "nod": -12}
    sea = breathe("blue", 0.28, 0.8, beats=3)
    beam = over(sea, run("warm", 3, width=13, way=side))
    beacon = Flow(
        body=[
            (1, {"turn": -5 * side, "shoulder": -4, "elbow": -5, "nod": -6}),
            (3.2, tower),
            (4.1, tower),
            (7.1, across),
            (10.1, tower),
            (13.1, across),
            (15.7, {}),
        ],
        light=[
            (0, fill("blue", 3, back=0.2)),
            (3, beam),
            # The lens faces out to sea halfway through each sweep.
            (5.2, over(beam, burst("white", 2.2)), 0.4),
            (8.2, over(beam, burst("white", 2.2)), 0.4),
            (11.2, over(beam, burst("white", 2.2)), 0.4),
            (13.2, fill("blue", 2.5, down=True), 1),
            (14.7, breathe("warm", 0.27, 0.45)),
        ],
        beat=random.uniform(0.45, 0.48) / speed,
        size=size * random.uniform(0.95, 1.05),
    )
    going = beacon.play(robot, "white")
    if random.choice((True, False)):
        await beacon.at(5.6)
        if going.done():
            return
        robot.say("[low, resonant] Bwoooooom.")
    await beacon.at(11.6)
    if going.done():
        return
    robot.say("[deep, fading] Bwooom.")
    await going
