import random

from pai_act.flow import Flow, burst, glow, over, run


async def red_light_green_light(robot, size=1.0, speed=1.0):
    """Bounds from side to side on green, freezes mid-stride on red, wobbles and escapes."""
    side = random.choice((-1, 1))
    left = {"turn": -17 * side, "tilt": 20 * side, "shoulder": -7, "elbow": -12, "nod": 4}
    right = {"turn": 17 * side, "tilt": -21 * side, "shoulder": 16, "elbow": 15, "nod": 9}
    stop = right | {"elbow": 6, "nod": 15}
    again = random.uniform(11, 12)
    game = Flow(
        body=[
            (1, {"turn": 6 * side, "elbow": 8, "nod": 4}),
            (2.5, left), (4, right), (5.5, left), (7, stop),
            (again - 1.2, stop),
            (again - 0.6, {"tilt": -15 * side, "nod": 12}), (again, stop),
            (again + 1.5, left), (again + 3, right), (again + 4.8, {}),
        ],
        light=[
            (0, glow("warm", 0.3)),
            (0.75, run("green", 1.5, back=0.68, way=side), 0.25),
            (7.2, over(burst("red", 2), glow("red", 0.78)), 0.08),
            (again - 0.15, run("green", 1.5, back=0.7, way=-side), 0.15),
            (again + 3, glow("warm", 0.35), 1.8),
        ],
        # Leave the roll motor time to reverse even on a small, double-speed stride.
        beat=max(0.36, random.uniform(0.5, 0.515) / speed), size=size * random.uniform(0.94, 1),
    )
    move = game.play(robot, "green")
    await game.at(1)
    robot.say("[playful] Green light!")
    await game.at(7.5)
    robot.say("[firmly] Red light!")
    await game.at(again)
    robot.say(random.choice(("[giggles] Green light!", "[excited] Green light!")))
    await move
