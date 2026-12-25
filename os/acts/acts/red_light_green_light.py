# Learned from: https://commons.wikimedia.org/wiki/File:Cutting_-_Sport.webm, seconds 16.625 to 23.625, by A. Delesse (Prométhée), CC BY-SA 3.0
# Follow the horse at eight frames a second. Two strides, fold back at 24,
# plant the feet on the other side at 37. Only the head gives it away at 44.
import random

from pai_act.flow import LEAN, REAR, Flow, burst, glow, over, run


async def red_light_green_light(robot, size=1.0, speed=1.0):
    """Gallops on green, freezes at full stretch on red, barely keeps still and breaks free giggling."""
    side = random.choice((-1, 1))
    back = REAR | {"turn": -17 * side, "tilt": 20 * side}
    stride = {"turn": 19 * side, "tilt": -20 * side, "shoulder": 18, "elbow": 24, "nod": 6}
    stop = LEAN | {"turn": -7 * side, "tilt": 27 * side}
    again = random.uniform(53, 55)
    game = Flow(
        body=[
            (4, back), (12, stride),
            (20, back | {"elbow": -15, "nod": -5}), (28, stride | {"elbow": 19}),
            (33, {"turn": -14 * side, "tilt": 16 * side, "shoulder": -6, "elbow": -7, "nod": -7}),
            (38, stop), (43, stop),
            (45, {"tilt": 20 * side, "nod": 13}), (47, stop), (again, stop),
            (again + 8, REAR | {"turn": 17 * side, "tilt": -20 * side}),
            (again + 16, stride | {"turn": -12 * side, "tilt": 14 * side}),
            (again + 21, {}),
        ],
        light=[
            (0, glow("warm", 0.3)),
            (2, run("green", 8, back=0.62, way=side), 1),
            (38, over(burst("red", 4), glow("red", 0.86)), 0.3),
            (again - 0.5, run("green", 6, back=0.75, way=-side), 0.5),
            (again + 16, glow("warm", 0.35), 5),
        ],
        beat=random.uniform(0.123, 0.126) / speed, size=size * random.uniform(0.93, 1),
    )
    move = game.play(robot, "green")
    await game.at(2)
    robot.say("[playful] Green light!")
    await game.at(39)
    robot.say("[firmly] Red light!")
    await game.at(again)
    robot.say(random.choice(("[giggles] Green light!", "[excited] Green light!")))
    await move
