import random

from pai_act.flow import Flow, breathe, fill, glow


async def shh(robot, size=1.0, speed=1.0):
    """Glances to one side and the other, sinks low, leans in close and lets its light go down to almost nothing: shh."""
    side = random.choice((-1, 1))
    look = {"shoulder": 4, "elbow": 12, "nod": 6}
    close = {"shoulder": -26, "elbow": 24, "nod": 15, "turn": 0}
    hush = Flow(
        body=[
            (1.2, look | {"turn": 18 * side, "tilt": 6 * side}), (2, look | {"turn": 18 * side, "tilt": 6 * side}),
            (3.8, look | {"turn": -18 * side, "tilt": -6 * side}), (4.6, look | {"turn": -18 * side, "tilt": -6 * side}),
            (7, close | {"tilt": 14 * side}), (8.6, close | {"tilt": 14 * side}),
            (9.6, close | {"tilt": 8 * side, "turn": 6 * side}), (10.6, close | {"tilt": 8 * side, "turn": -6 * side}), (11.4, close | {"tilt": 14 * side}),
            (14, {}),
        ],
        light=[(0, glow("white", 0.9)), (4.2, fill("blue", 2.6, level=0.8, back=0.04, down=True), 1.2), (11.5, breathe("warm", 0.08, 0.3), 2)],
        beat=0.46 / speed,
        size=size,
    )  # fmt: skip
    going = hush.play(robot, "blue")
    await hush.at(6.6)
    robot.say(random.choice(("[whispers] Shhhhh...", "[whispers, secretive] Shh. Shh.")))
    await going
