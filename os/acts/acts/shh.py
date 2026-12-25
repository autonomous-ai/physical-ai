import random

from pai_act.flow import LEAN, Flow, breathe, glow


async def shh(robot, size=1.0, speed=1.0):
    """Checks one side and the other, leans right in to you, lets its light sink to a glimmer and shakes its head: shh, not a sound."""
    side = random.choice((-1, 1))
    look = {"shoulder": 8, "elbow": 6, "nod": 0}
    close = LEAN | {"tilt": 14 * side}
    hush = Flow(
        body=[
            (1.6, look | {"turn": 20 * side}), (2.4, look | {"turn": 20 * side}),
            (4.6, look | {"turn": -20 * side}), (5.4, look | {"turn": -20 * side}),
            (8, close | {"turn": 0}), (9.6, close),
            (10.4, close | {"turn": 7}), (11.6, close | {"turn": -7}), (12.8, close | {"turn": 5}), (13.6, close | {"turn": 0}), (14.8, close),
            (18, {}),
        ],
        light=[(0, glow("white", 0.85)), (5.6, glow("white", 0.10), 3), (15, breathe("warm", 0.10, 0.35, 6), 2.5)],
        beat=0.42 / speed,
        size=size,
    )  # fmt: skip
    going = hush.play(robot, "white")
    await hush.at(7.8)
    robot.say(random.choice(("[whispers] Shhhhhh...", "[whispers, secretive] Shh! Shhhh...")))
    await going
