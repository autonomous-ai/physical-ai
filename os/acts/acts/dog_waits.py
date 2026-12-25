import random

from pai_act.flow import COIL, Flow, breathe, burst, fill, glow, over, run


async def dog_waits(robot, size=1.0, speed=1.0):
    """Sits low with its nose up, wiggles and barks, sinks with a whine and perks up again like a waiting dog."""
    side = random.choice((-1, 1))
    sit = COIL | {"elbow": -23, "nod": 17, "tilt": 16 * side}
    bark = {"shoulder": -19, "elbow": -11, "nod": 17, "tilt": 0, "sway": 9 * side, "throw": 0.16}
    droop = COIL | {"nod": -17, "tilt": 0, "sway": 0}
    wait = Flow(
        body=[
            (2, sit),
            (3.1, sit),
            (4, {"nod": 5, "tilt": 2 * side}),
            (4.8, bark),
            (5.5, {"nod": 6, "elbow": -18}),
            (6.2, bark),
            (7.5, {"nod": 12, "sway": 6 * side}),
            (9.5, droop),
            (10.6, droop),
            (12.4, sit | {"elbow": -15, "tilt": -16 * side}),
            (13.2, {"nod": 17}),
            (15.2, {}),
        ],
        light=[
            (0, fill("warm", 2, level=0.65, back=0.3)),
            (4, over(burst("white", 1.3), run("yellow", 1.4, way=side)), 0.15),
            (5.4, over(burst("white", 1.4), glow("yellow", 0.65)), 0.15),
            (7.5, glow("orange", 0.12), 1.8),
            (10.7, fill("warm", 1.7, level=1, back=0.14), 0.4),
            (13, breathe("warm", 0.48, 0.83), 1.8),
        ],
        beat=max(0.41, random.uniform(0.46, 0.49) / speed),
        size=min(size, 1.05),
    )
    going = wait.play(robot)
    await wait.at(4)
    if going.done():
        return
    if side > 0:
        robot.say("[eager, puppy bark] Arf! Arf!")
    else:
        robot.say("[excited puppy] Ruff! Ruff!")
    await wait.at(7.5)
    if not going.done():
        robot.say("[soft, whining] Mmmh...")
    await going
