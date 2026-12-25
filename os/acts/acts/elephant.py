import random

from pai_act.flow import Flow, breathe, burst, fill, over, run, twinkle


async def elephant(robot, size=1.0, speed=1.0):
    """Swings a low trunk through blue water, curls it high and trumpets in a shower of silver drops."""
    side = random.choice((-1, 1))
    scoop = {"turn": 17 * side, "tilt": -14 * side, "shoulder": -7, "elbow": -27, "nod": -13}
    trumpet = {"turn": -9 * side, "tilt": 15 * side, "shoulder": 8, "elbow": 30, "nod": 17}
    trunk = Flow(
        body=[
            (2.2, {"turn": -18 * side, "tilt": 13 * side, "shoulder": -11, "elbow": -21, "nod": -8}),
            (5, scoop),
            (6, scoop),
            (7.6, {"turn": 0, "tilt": 0, "shoulder": 5, "elbow": -9, "nod": -5}),
            (9.8, trumpet),
            (10.9, {"turn": -6 * side, "tilt": 6 * side, "shoulder": 5, "elbow": 20, "nod": 3}),
            (12, trumpet),
            (13, {"turn": -5 * side, "shoulder": 9, "elbow": 28, "nod": 14}),
            (15.5, {}),
        ],
        light=[
            (0, run("blue", 3, width=15, back=0.3, way=side)),
            (2, fill("cyan", 4, back=0.12)),
            (7.6, run("cyan", 1.5, back=0.4, way=-side)),
            (9, over(burst("white", 2), twinkle("cyan", beats=1.5)), 0.3),
            (11.6, over(burst("cyan", 2), twinkle("white", beats=2)), 0.3),
            (13, breathe("warm", 0.27, 0.6), 2),
        ],
        beat=random.uniform(0.45, 0.48) / speed,
        size=size * random.uniform(0.92, 1.03),
    )
    going = trunk.play(robot, "cyan")
    if random.choice((True, False)):
        await trunk.at(5.1)
        if going.done():
            return
        robot.say("[deep, inhaling] Hrrrmmm.")
    await trunk.at(9.6)
    if going.done():
        return
    robot.say("[trumpeting, rising] Prrrraaaah!")
    await going
