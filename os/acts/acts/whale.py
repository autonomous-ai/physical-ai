# Learned from: https://commons.wikimedia.org/wiki/File:Singing_Humpback.webm, 18–26 s, Sylke Rohrlach, CC BY-SA 4.0
import random

from pai_act.flow import CHIN_UP, COIL, Flow, burst, fill, glow, over, run


async def whale(robot, size=1.0, speed=1.0):
    """Rolls up from deep blue water, calls at the surface in a plume of white and dives nose first."""
    side = random.choice((-1, 1))
    below = COIL | {"turn": -17 * side, "tilt": 18 * side, "nod": -10}
    crest = CHIN_UP | {"turn": -8 * side, "tilt": 10 * side}
    dive = COIL | {"turn": 17 * side, "tilt": -20 * side, "nod": -17}
    deep = glow((0, 0.15, 0.95))
    spray = over(glow("cyan"), burst("white", 2.4), run("white", 2.5, width=17, way=side))
    swim = Flow(
        # The snout reaches the surface first. The back stays high as the head rolls under.
        body=[
            (1.7, below),
            (3, {"nod": 5, "elbow": -16}),
            (5.9, crest),
            (6.7, crest),
            (8.5, {"turn": 9 * side, "tilt": -11 * side, "shoulder": 20, "elbow": 19, "nod": -13}),
            (10.4, {"turn": 18 * side, "tilt": -19 * side, "shoulder": 5, "elbow": -6, "nod": -17}),
            (12.8, dive),
            (13.8, dive),
            (15.7, {}),
        ],
        light=[
            (0, deep),
            (2, fill("blue", 3, back=0.22), 1),
            (4.3, glow("cyan"), 1.5),
            (5.6, spray, 0.5),
            (7.7, over(glow("blue", 0.7), run("cyan", 3, width=18, way=side)), 1.3),
            (10.3, deep, 2.4),
            (13, glow("blue", 0.12), 2.7),
        ],
        beat=random.uniform(0.47, 0.49) / speed,
        size=size * random.uniform(0.95, 1.04),
    )
    going = swim.play(robot, "blue")
    if random.choice((True, False)):
        await swim.at(1.9)
        robot.say("[soft bubbling] Blub blub.")
    await swim.at(6.2)
    robot.say("[long, low whale call] Mwooooooo!")
    await going
