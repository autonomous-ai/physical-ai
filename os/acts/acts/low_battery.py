# Learned from: https://commons.wikimedia.org/wiki/File:Cat_yawning_in_slow_motion.webm
# Seconds 11.75–18.75, by Grendelkhan, CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/).
# Adapt the slow fall of the chin, a last turn at 4–5 s, then chin on paws.
# The lamp gets one green recharge to bring it home.
import random

from pai_act.flow import CURL, TALL, Flow, fill, glow


async def low_battery(robot, size=1.0, speed=1.0):
    """Four green bars drain to one blinking red dot. It powers down, then a green recharge lifts its head."""

    def charge(t, pixel):
        if t < 4:
            bars, colour = (4 if t < 2 else 3), (0, 1, 0.1)
        elif t < 7:
            bars, colour = 2, (1, 0.5, 0)
        elif t < 9.7:
            bars, colour = 1, (1, 0, 0)
        else:
            return (1, 0, 0) if pixel == 16 and (t < 10.3 or 10.7 < t < 11.2) else (0, 0, 0)
        position = (pixel - 13) % 32
        return colour if position < 8 * bars and position % 8 < 7 else (0, 0, 0)

    side = random.choice((-1, 1))
    flat = CURL | {"turn": 12 * side, "tilt": 16 * side}
    draining = Flow(
        body=[
            (1.8, TALL), (2.5, TALL),
            (4, {"shoulder": 11, "elbow": 10, "nod": -4, "turn": 6 * side}),
            (7, {"shoulder": -6, "elbow": -15, "nod": -10, "tilt": 8 * side}),
            (8.8, {"turn": -16 * side, "elbow": -9, "nod": 1}),
            (10.9, flat), (12.4, flat), (14.4, {}),
        ],
        light=[
            (0, charge), (12.3, fill("green", 1.8, level=1), 0.25),
            (14.2, glow("green", 0.65), 0.5),
        ],
        beat=random.uniform(0.47, 0.49) / speed, size=size * random.uniform(0.95, 1),
    )
    going = draining.play(robot, "green")
    await draining.at(4)
    robot.say("[electronic, high] Beep!")
    await draining.at(7)
    robot.say("[lower, weak] Beep.")
    await draining.at(9.7)
    if side > 0:
        robot.say("[electronic, falling pitch] Bwooooop...")
    else:
        robot.say("[robotic, slowing down] Bzzzzzt...")
    await going
