import random

from pai_act.flow import Flow, breathe, burst, glow, over, twinkle


async def peekaboo(robot, size=1.0, speed=1.0):
    """Hides its face down in the dark, waits, waits... and springs up with all its light on: peekaboo! Twice."""
    side = random.choice((-1, 1))
    wait = random.choice((1.5, 2.5))
    hidden = {"shoulder": -20, "elbow": -16, "nod": -17, "turn": 0, "tilt": 0}
    boo = {"shoulder": 4, "elbow": 18, "nod": 17}
    first, second = 2.4 + wait, 9 + 2 * wait
    game = Flow(
        body=[
            (2, hidden), (first, hidden),
            (first + 2, boo | {"turn": 16 * side, "tilt": 18 * side}), (first + 3, boo | {"turn": 16 * side, "tilt": 18 * side}),
            (first + 5, hidden), (second - 0.8, hidden), (second, hidden | {"tilt": -8 * side}),
            (second + 2, boo | {"turn": -16 * side, "tilt": -18 * side}),
            (second + 4, boo | {"shoulder": 12, "elbow": 28, "tilt": 0, "turn": -6 * side, "sway": 9, "side": 1}), (second + 6, boo | {"shoulder": 10, "elbow": 26, "sway": 8}),
            (second + 8.5, {}),
        ],
        light=[
            (0, glow("warm", 0.6)), (0.6, glow("purple", 0.05), 1.2),
            (first + 0.4, over(burst("yellow", 5, low=0.5), twinkle("pink", beats=2)), 0.3),
            (first + 3.2, glow("purple", 0.05), 1.4),
            (second + 0.4, over(burst("pink", 6, low=0.5), twinkle("yellow", beats=2)), 0.3),
            (second + 6.4, breathe("warm", 0.4, 0.8), 1.5),
        ],
        beat=0.4 / speed,
        size=size,
    )  # fmt: skip
    going = game.play(robot, "yellow")
    await game.at(first + 0.6)
    robot.say("[playful, bright] Peekaboo!")
    await game.at(second - 1)
    robot.say("[whispers, playful] Where am I?")
    await game.at(second + 0.6)
    robot.say("[giggles] Boo!")
    await going
