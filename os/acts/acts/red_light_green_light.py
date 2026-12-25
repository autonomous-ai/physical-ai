import random

from pai_act.flow import Flow, burst, glow, over, run


async def red_light_green_light(robot, size=1.0, speed=1.0):
    """Skips on green, freezes with a red stare, then dashes off the other way on green."""
    side = random.choice((-1, 1))
    go = {"shoulder": 5, "elbow": 12, "nod": 8, "sway": 12 * side, "dip": 6, "side": 1.8}
    stop = {"turn": 13 * side, "shoulder": 16, "elbow": 2, "tilt": -19 * side, "nod": 14, "sway": 0, "dip": 0}
    again = random.uniform(11, 12.5)
    game = Flow(
        body=[
            (1, {"turn": -4 * side, "elbow": -6, "nod": -5}),
            (3, go), (5.5, {"elbow": 18}),
            (7, stop), (again, stop),
            (again + 2, go | {"turn": 0, "tilt": 0, "sway": -13 * side, "elbow": 19}),
            (again + 3.25, {"shoulder": 0, "elbow": 12, "nod": 5, "dip": 3}),
            (again + 5.25, {}),
        ],
        light=[
            (0, glow("warm", 0.3)),
            (0.75, run("green", 1.8, back=0.62, way=side), 0.25),
            (7.2, over(burst("red", 2), glow("red", 0.78)), 0.08),
            (again - 0.15, run("green", 1.5, back=0.7, way=-side), 0.15),
            (again + 3.25, glow("warm", 0.35), 2),
        ],
        beat=random.uniform(0.455, 0.485) / speed, size=size * random.uniform(0.94, 1.04),
    )
    move = game.play(robot, "green")
    await game.at(1)
    if move.done():
        return
    robot.say("[playful] Green light!")
    await game.at(7.5)
    if move.done():
        return
    robot.say("[firmly] Red light!")
    await game.at(again)
    if move.done():
        return
    robot.say(random.choice(("[giggles] Green light!", "[excited] Green light!")))
    await move
