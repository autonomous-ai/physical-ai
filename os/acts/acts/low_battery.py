import random

from pai_act.flow import CURL, TALL, Flow, glow


async def low_battery(robot, size=1.0, speed=1.0):
    """Its green charge runs down to amber, then one blinking red bar. It tries to rise and powers down."""

    def charge(t, pixel):
        # Four battery bars. Each extinguished bar stays dark.
        if t < 7:
            bars = max(1, 4 - int(t / 2))
            colour = (0, 1, 0.12) if bars > 2 else (1, 0.48, 0) if bars == 2 else (1, 0, 0)
        else:
            bars = 1
            colour = (1, 0, 0) if 7.85 <= t <= 8.6 or 9.85 <= t <= 10.6 else (0, 0, 0)
        return colour if pixel < 8 * bars and pixel % 8 < 6 else (0, 0, 0)

    side = random.choice((-1, 1))
    flat = CURL | {"turn": 12 * side, "tilt": 19 * side}
    draining = Flow(
        body=[
            (1.7, TALL), (2.5, TALL),
            (4, {"shoulder": 10, "elbow": 12, "nod": -4, "turn": 7 * side}),
            (6, {"shoulder": -5, "elbow": -9, "nod": -11, "tilt": 12 * side}),
            (7.2, {"elbow": -18}),
            (8, {"elbow": -8, "nod": 1}), (9, {"elbow": -20, "nod": -12}),
            (10, {"elbow": -11, "nod": -3}), (11.5, flat), (13.5, flat),
            (16, {}),
        ],
        light=[(0, charge), (10.6, glow("off"), 0.5)],
        beat=random.uniform(0.445, 0.47) / speed, size=size * random.uniform(0.95, 1),
    )
    going = draining.play(robot, "red")
    await draining.at(8)
    robot.say("[electronic, high] Beep!")
    await draining.at(10)
    robot.say("[lower, weak] Beep.")
    await draining.at(10.6)
    if side > 0:
        robot.say("[electronic, falling pitch] Bwooooop...")
    else:
        robot.say("[robotic, slowing down] Bzzzzzt...")
    await going
