import math
import random

from pai_act.flow import Flow, burst, fill, glow


def fingers(beat, pixel):
    # Five gold spokes open like a hand.
    v = (0.5 + 0.5 * math.cos(5 * math.tau * pixel / 32)) ** 2
    return v, v * (0.6 + 0.2 * math.sin(math.pi * beat)), 0.02


async def high_five(robot, size=1.0, speed=1.0):
    """Raises five golden fingers, hangs in the air, then meets your high five in a burst of light."""
    side = random.choice((-1, 1))
    ready = {"turn": -10 * side, "tilt": 19 * side, "shoulder": 2, "elbow": 28, "nod": 11}
    slap = Flow(
        body=[
            (1.5, {"turn": 8 * side, "tilt": -7 * side, "elbow": -12, "shoulder": -9, "nod": -7}),
            (4.2, ready),
            (5.8, ready),
            (7.1, {"turn": 3 * side, "tilt": 0, "shoulder": 17, "elbow": 15, "nod": 1}),
            (8.7, {"turn": -4 * side, "tilt": -17 * side, "shoulder": -3, "elbow": 27, "nod": 11}),
            (10.2, {"turn": 2 * side, "tilt": 6 * side, "shoulder": 3, "elbow": 8, "nod": -5}),
            (12.5, {}),
        ],
        light=[
            (0, fill("orange", 3.8)), (3.3, fingers, 0.9),
            (6.9, burst("white", 2.4), 0.18), (8.3, fingers), (10, glow("off"), 2.5),
        ],
        beat=random.uniform(0.44, 0.48) / speed, size=size * random.uniform(0.94, 1.03),
    )
    move = slap.play(robot, "yellow")
    await slap.at(2.1)
    robot.say(random.choice(("[excited] Up high!", "[playful] High five!")))
    await slap.at(7.1)
    robot.say("[laughs] Yeah!")
    await move
