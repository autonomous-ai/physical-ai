import random

from pai_act.flow import Flow, burst, fill, glow, over, run, twinkle


async def cheer(robot, size=1.0, speed=1.0):
    """Springs up twice in a shower of gold sparks, higher the second time."""
    side = random.choice((-1, 1))
    crouch = {"turn": -7 * side, "tilt": 11 * side, "shoulder": -9, "elbow": -15, "nod": -11}
    jump = Flow(
        body=[
            (1.3, {"turn": -9 * side, "tilt": 11 * side, "shoulder": -12, "elbow": -17, "nod": -10}),
            (3, {"turn": 12 * side, "tilt": -20 * side, "shoulder": 9, "elbow": 18, "nod": 9}),
            (4.7, crouch),
            (5.3, crouch),
            (7.3, {"turn": -13 * side, "tilt": 22 * side, "shoulder": 17, "elbow": 29, "nod": 14}),
            (8.5, {"turn": 9 * side, "tilt": -14 * side, "shoulder": 14, "elbow": 25, "nod": 9}),
            (9.6, {"turn": -7 * side, "tilt": 13 * side, "shoulder": 10, "elbow": 19, "nod": 11}),
            (10.8, {"turn": 4 * side, "tilt": -6 * side, "shoulder": 2, "elbow": 3, "nod": -4}),
            (12.2, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.2, fill("orange", 1.9), 1),
            (2.8, burst("yellow", 2, start=16), 0.2),
            (4.1, run("orange", 1.8, way=side), 0.7),
            (5.4, fill("yellow", 1.6), 0.6),
            (7, over(burst("yellow", 3, start=16), twinkle("white", beats=1.6)), 0.2),
            (9.8, twinkle("orange", beats=2), 1),
            (10.9, glow("warm", 0.4), 1.4),
        ],
        beat=random.uniform(0.53, 0.57) / speed,
        size=size * random.uniform(0.95, 1.02),
    )
    jumping = jump.play(robot, "yellow")
    if hasattr(robot, "say"):
        await jump.at(1.6)
        if jumping.done():
            return
        robot.say("[excited] Woo!")
        await jump.at(5.6)
        if jumping.done():
            return
        if side == 1:
            robot.say("[cheering] Woo-hoo!")
        else:
            robot.say("[cheering] Yaaay!")
    await jumping
