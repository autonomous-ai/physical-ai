import random

from pai_act.flow import Flow, breathe, burst, fill, over, run


async def dog_waits(robot, size=1.0, speed=1.0):
    """Sits low with its nose up, wiggles and barks, sinks with a whine and perks up again like a waiting dog."""
    side = random.choice((-1, 1))
    sit = {"shoulder": -28, "elbow": -21, "nod": 17, "tilt": 15 * side}
    wag = {"shoulder": -21, "elbow": -12, "nod": 13, "tilt": 0, "sway": 9 * side, "throw": 0.3, "dip": 6}
    wait = Flow(
        body=[
            (2, sit),
            (4, sit),
            (5, wag),
            (7.5, wag),
            (9.5, {"shoulder": -28, "elbow": -29, "nod": 8, "sway": 0, "dip": 0}),
            (10.5, {"nod": 8}),
            (12, {"elbow": -14, "nod": 17, "tilt": -17 * side}),
            (13, {"nod": 17}),
            (15, {}),
        ],
        light=[
            (0, fill("warm", 2, back=0.3)),
            (4, over(run("yellow", 1.5, way=side), breathe("orange", 0.5, 1, 1))),
            (7.6, breathe("warm", 0.25, 0.5), 1.7),
            (10.7, burst("yellow", 2, start=16), 0.2),
            (12, breathe("warm", 0.45, 0.85)),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=min(size, 1.08),
    )
    going = wait.play(robot)
    await wait.at(4)
    if going.done():
        return
    if side > 0:
        robot.say("[eager, puppy bark] Arf! Arf!")
    else:
        robot.say("[playful] Ruff? Ruff!")
    await wait.at(8.4)
    if not going.done():
        robot.say("[soft, whining] Mmmh...")
    await going
