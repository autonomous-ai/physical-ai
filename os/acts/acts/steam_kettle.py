import random

from pai_act.flow import CHIN_UP, COIL, Flow, breathe, fill, glow, over, run, twinkle


async def steam_kettle(robot, size=1.0, speed=1.0):
    """Glows like a kettle coming to the boil, bubbling low, whistling up high and settling with a soft hiss."""
    side = random.choice((-1, 1))
    boil = {"shoulder": -14, "elbow": -12, "nod": 1, "sway": 5 * side, "throw": 0.2, "dip": 7}
    spout = CHIN_UP | {"turn": 17 * side, "tilt": -19 * side, "sway": 0, "dip": 0}
    kettle = Flow(
        body=[
            (2, COIL),
            (3, COIL),
            (4.5, boil),
            (6.5, boil),
            (9.5, spout),
            (11.5, spout),
            (14.3, {}),
        ],
        light=[
            (0, fill("orange", 3, back=0.13)),
            (2.8, over(glow("red", 0.65), twinkle("orange", beats=1.6)), 1.3),
            (6.5, over(breathe("red", 0.65, 1, 1.5), run("yellow", 1.7, way=side)), 0.8),
            (9.2, fill("white", 0.65, level=1, back=0.38), 0.25),
            (10.2, twinkle("white", low=0.4, high=1, beats=2), 0.6),
            (11.8, glow("warm", 0.43), 2.4),
        ],
        beat=random.uniform(0.47, 0.51) / speed,
        size=min(size, 1.06),
    )
    going = kettle.play(robot, "orange")
    await kettle.at(4)
    robot.say("[bubbling] Blub-blub-blub...")
    await kettle.at(9.4)
    robot.say("[high, sustained kettle whistle] Wheeeeeeeee!")
    await kettle.at(12.1)
    robot.say("[soft hiss] Pssshhh.")
    await going
