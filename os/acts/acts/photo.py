# Learned from: https://commons.wikimedia.org/wiki/File:High_Speed_Flash_Photography.webmhd.webm
# Seconds 135.875–142.875, by Mechelelewis, CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/).
# Half-second beats. Adapt the hands setting the flash, the lights dimming at 2.5,
# the outstretched hold and the white frame at 10. Add a small test click first.
import random

from pai_act.flow import LEAN, TALL, Flow, glow, run


async def photo(robot, size=1.0, speed=1.0):
    """Tries the shutter, leans in to frame a portrait, holds still for a big flash and lifts up in gold."""
    side = random.choice((-1, 1))
    aim = LEAN | {"turn": 0, "tilt": 0}
    shutter = Flow(
        body=[
            (1.4, {"shoulder": -9, "elbow": -4, "turn": 12 * side, "tilt": -12 * side}),
            (2.8, {"shoulder": 6, "elbow": 3, "turn": 4 * side, "tilt": 16 * side}),
            (3.8, {"shoulder": 0, "elbow": 10, "nod": 8}),
            (5.5, {"shoulder": -8, "elbow": -10, "nod": -9, "turn": -9 * side, "tilt": 9 * side}),
            (7.9, aim), (10.3, aim),
            (12.2, TALL | {"nod": 7, "tilt": -10 * side, "turn": -6 * side}),
            (14.4, {}),
        ],
        light=[
            (0, run("cyan", 2, way=side)), (2.1, glow("green", 0.23), 0.65),
            (2.85, glow("white", 0.48), 0.15), (3.25, glow("off"), 0.15),
            (4, run("cyan", 2.5, way=-side), 0.6), (7.1, glow("green", 0.32), 0.8),
            (9.15, glow("off"), 0.35), (9.8, glow((1, 1, 1)), 0.2),
            (10.45, glow("off"), 0.15), (10.8, glow("yellow"), 1.4),
            (12.5, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.493, 0.503) / speed, size=size * random.uniform(0.96, 1),
    )
    going = shutter.play(robot, "white")
    await shutter.at(3)
    robot.say("[soft shutter click] Chick.")
    await shutter.at(7.8)
    if side > 0:
        robot.say("[playful, smiling] Cheese!")
    else:
        robot.say("[bright, playful] Smile!")
    await shutter.at(10)
    robot.say("[crisp camera shutter] Ka-CLICK!")
    await going
