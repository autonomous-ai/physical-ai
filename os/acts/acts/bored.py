# Learned from: https://commons.wikimedia.org/wiki/File:Cat_yawning_in_slow_motion.webm, seconds 12 to 19, by Grendelkhan, CC BY-SA 4.0.
# Four frames per beat at 8 fps. Eyes narrow, chin lowers over the paws (frames 19-34), one glance aside, then still.
import random

from pai_act.flow import CURL, Flow, fill, glow, run


async def bored(robot, size=1.0, speed=1.0):
    """Gives a long bored sigh, sinks chin first over its feet and glances sideways without lifting its head."""
    side = random.choice((-1, 1))
    down = CURL | {"turn": 0, "tilt": 0}
    glance = down | {"turn": 19 * side, "tilt": 18 * side}
    idle = Flow(
        body=[
            (1.5, {"shoulder": -6, "elbow": 3, "nod": 12}),
            (2.8, {"turn": -9 * side, "tilt": -19 * side, "nod": 4}),
            (4.6, {"turn": 0, "tilt": 0, "nod": 0}),
            (8.4, down),
            (9, down),
            (10.5, glance),
            (12, glance),
            (13.7, {}),
        ],
        light=[
            (0, run("warm", 6, width=18, back=0.45, way=-side)),
            (3, glow("warm", 0.7), 1.5),
            (4.7, fill("orange", 3.6, level=0.7, back=0.09, down=True), 0.65),
            (9, run("orange", 10, width=11, back=0.08, way=side), 1),
            (11, glow("warm", 0.22), 2.8),
        ],
        beat=0.5 / speed,
        size=min(size, 1.04),
    )
    going = idle.play(robot)
    await idle.at(5.1)
    robot.say("[bored, drawn-out groan] Uhhhhhhh...")
    await going
