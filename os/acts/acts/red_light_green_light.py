import random

from pai_act.flow import Flow, burst, glow, over, run


async def red_light_green_light(robot, size=1.0, speed=1.0):
    """Skips on green, freezes with a red stare, then dashes off the other way on green."""
    side = random.choice((-1, 1))
    go = {"shoulder": 5, "elbow": 12, "nod": 8, "sway": 12 * side, "dip": 6, "side": 1.8}
    stop = {"turn": 6 * side, "shoulder": 10, "elbow": -7, "tilt": -10 * side, "nod": 7, "sway": 0, "dip": 0}
    again = random.uniform(11, 12.5)
    game = Flow(
        body=[
            (1, {"turn": -4 * side, "elbow": -6, "nod": -5}),
            (3, go), (6, {"elbow": 9}),
            (8, stop), (again, stop),
            (again + 2, go | {"turn": 0, "tilt": 0, "sway": -13 * side, "elbow": 19}),
            (again + 5, {"shoulder": 0, "elbow": 12, "nod": 5, "dip": 3}),
            (again + 7, {}),
        ],
        light=[
            (0, glow("warm", 0.3)),
            (1, run("green", 1.8, back=0.62, way=side), 0.45),
            (7, over(burst("red", 2), glow("red", 0.78)), 0.3),
            (again, run("green", 1.5, back=0.7, way=-side), 0.4),
            (again + 5, glow("warm", 0.35), 2),
        ],
        beat=random.uniform(0.455, 0.485) / speed, size=size * random.uniform(0.94, 1.04),
    )
    move = game.play(robot, "green")
    await game.at(1)
    robot.say("[playful] Green light!")
    await game.at(7)
    robot.say("[firmly] Red light!")
    await game.at(again)
    robot.say(random.choice(("[giggles] Green light!", "[excited] Green light!")))
    await move
