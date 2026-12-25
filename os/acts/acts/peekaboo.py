import random

from pai_act.flow import CURL, LEAN, Flow, breathe, burst, glow, over, twinkle


async def peekaboo(robot, size=1.0, speed=1.0):
    """Buries its face and puts out its light, waits, waits... and pops up right at you with every light on: peekaboo!"""
    side = random.choice((-1, 1))
    wait = random.choice((3, 4.5))
    hidden = CURL | {"shoulder": 4, "elbow": -26}
    boo = LEAN | {"shoulder": 18, "elbow": 6}
    up = 3 + wait  # it comes up
    game = Flow(
        body=[
            (2.6, hidden), (up - 1.4, hidden),
            (up - 0.7, hidden | {"tilt": 6 * side}), (up, hidden | {"tilt": 0}),  # a wriggle: it can't wait
            (up + 2, boo | {"tilt": 16 * side}), (up + 3.2, boo | {"tilt": 16 * side}),
            (up + 5, boo | {"elbow": 16, "tilt": 0, "sway": 10, "throw": 0.5, "side": 1}), (up + 7.5, boo | {"elbow": 14, "sway": 8}),
            (up + 10, {}),
        ],
        light=[
            (0, glow("warm", 0.7)), (0.8, glow("off"), 1.6),
            (up + 0.5, over(burst("yellow", 6, low=0.6), twinkle("pink", low=0.2, beats=2.5)), 0.3),
            (up + 7.5, breathe("warm", 0.45, 0.8), 1.5),
        ],
        beat=0.4 / speed,
        size=size,
    )  # fmt: skip
    going = game.play(robot, "yellow")
    await game.at(up - 1.6)
    robot.say("[whispers, teasing] Where am I?")
    await game.at(up + 0.6)
    robot.say("[bright, laughing] Peekaboo!")
    await game.at(up + 4.6)
    robot.say("[giggles]")
    await going
