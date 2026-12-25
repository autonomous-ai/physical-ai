import random

from pai_act.flow import CHIN_UP, Flow, burst, fill, glow, over, run


async def cheer(robot, size=1.0, speed=1.0):
    """Gives a little whoop, winds right down and springs up cheering in a whirl of gold."""
    side = random.choice((-1, 1))
    crouch = {"turn": -9 * side, "tilt": 14 * side, "shoulder": -17, "elbow": -23, "nod": -9}
    high = CHIN_UP | {"turn": 6 * side, "tilt": -17 * side}
    gold = (1, 0.59, 0.01)
    sparks = over(glow(gold, 0.76), run((1, 0.94, 0.36), beats=1.25, width=10, way=side))
    jump = Flow(
        body=[
            (1, {"turn": -5 * side, "tilt": 7 * side, "shoulder": -5, "elbow": -8, "nod": -5}),
            (2.2, {"turn": 9 * side, "tilt": -13 * side, "shoulder": 4, "elbow": 8, "nod": 6}),
            (4, crouch),
            (4.7, crouch),
            (7, high),
            (7.5, high),
            (8.7, {"turn": -11 * side, "tilt": 18 * side, "shoulder": 16, "elbow": 22, "nod": 8}),
            (9.8, {"turn": 7 * side, "tilt": -10 * side, "shoulder": 10, "elbow": 18, "nod": 11}),
            (11, {"turn": -2 * side, "tilt": 4 * side, "shoulder": 0, "elbow": -2, "nod": -4}),
            (12.2, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.5, fill("orange", 1.9, level=0.75), 0.8),
            (2.1, burst("orange", start=16), 0.3),
            (2.9, glow("orange", 0.17), 1.3),
            (4.7, fill(gold, 2.3), 0.4),
            (6.9, over(burst("yellow", 2.3, start=16), sparks), 0.3),
            (8, sparks, 0.5),
            (9.7, run(gold, beats=2, width=14, back=0.26, way=side), 1),
            (10.8, glow("warm", 0.4), 1.5),
        ],
        beat=random.uniform(0.54, 0.58) / speed,
        size=size * random.uniform(0.95, 1.02),
    )
    jumping = jump.play(robot, "yellow")
    if hasattr(robot, "say"):
        await jump.at(2.4)
        if jumping.done():
            return
        robot.say("[excited] Woo!")
        await jump.at(7.2)
        if jumping.done():
            return
        if side == 1:
            robot.say("[cheering, jubilant] Woo-hoo!")
        else:
            robot.say("[cheering, jubilant] Yaaay!")
    await jumping
