import math
import random

from pai_act.flow import COIL, Flow, burst, glow, over


async def penguin(robot, size=1.0, speed=1.0):
    """A black and white penguin waddles, slips sideways on the ice, then pops upright with a squeak."""
    side = random.choice((-1, 1))

    def plumage(t, pixel):
        if 14 <= pixel <= 18:
            return (1, 0.32, 0)
        if pixel < 8 or pixel > 24:
            return (0, 0, 0)
        # The white belly rocks with the steps, first bright on one side, then the other.
        sway = math.sin((t - 1.25) * math.pi / 1.5)
        strength = 0.74 + 0.26 * sway * (side if pixel < 16 else -side)
        return (strength, strength, strength)

    def step(direction):
        return {"turn": direction * 8, "tilt": direction * 18, "shoulder": 6, "elbow": 11, "nod": 0}

    up = {"turn": 0, "tilt": 0, "shoulder": 13, "elbow": 20, "nod": -2}
    slipped = COIL | {"elbow": -25, "turn": -4 * side, "tilt": 34 * side, "nod": 8}
    waddle = Flow(
        body=[
            (1.1, up),
            (2, step(side)), (2.75, up), (3.5, step(-side)), (4.25, up),
            (5, step(side)), (5.75, up), (6.5, step(-side)),
            (7.5, up), (9.8, slipped), (10.6, slipped),
            (13.6, {"turn": 0, "tilt": -9 * side, "shoulder": 19, "elbow": 26, "nod": 5}),
            (16, {}),
        ],
        light=[
            (0, plumage), (8.7, burst("cyan", 2, start=16), 0.8),
            (10.4, plumage, 1.3), (13.3, over(plumage, burst("white", 1)), 0.4),
            (14.2, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.445, 0.468) / min(speed, 1.15), size=min(size, 1.12) * random.uniform(0.94, 1),
    )
    going = waddle.play(robot, "white")
    await waddle.at(2.2)
    robot.say("[tiny, bouncy] Waddle, waddle.")
    await waddle.at(9.8)
    if side > 0:
        robot.say("[startled squeak] Whoops!")
    else:
        robot.say("[slipping, high squeak] Wheee!")
    await waddle.at(13.7)
    robot.say("[tiny, triumphant] Hnk!")
    await going
