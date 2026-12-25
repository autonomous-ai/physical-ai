import random

from pai_act.flow import COIL, TALL, Flow, breathe, burst, glow, over, run


async def copy_me(robot, size=1.0, speed=1.0):
    """Stretches tall and tucks low, gives you a turn after each, then celebrates with a bright wiggle."""
    side = random.choice((-1, 1))
    high = TALL | {"nod": 14, "turn": 15 * side, "tilt": -23 * side}
    low = COIL | {"nod": -14, "turn": -15 * side, "tilt": 23 * side}
    watch = {"shoulder": 7, "elbow": 4, "nod": 13, "turn": 0, "tilt": 0}
    cheer = {"shoulder": 15, "elbow": 23, "nod": 11, "sway": 11 * side, "throw": 0.2, "dip": 5}
    show = run("cyan", 1.8, back=0.62, way=side)
    your_turn = breathe("warm", 0.5, 1, beats=2.5)
    game = Flow(
        body=[
            (2, high),
            (3, high),
            (5, watch),
            (6.8, watch),
            (9.3, low),
            (10.3, low),
            (12.8, watch),
            (14.6, watch),
            (16.2, cheer),
            (18, cheer),
            (20, {}),
        ],
        light=[
            (0, show),
            (4, your_turn, 0.7),
            (6.8, show, 0.6),
            (11.8, your_turn, 0.7),
            (14.7, over(burst("white", 2), run("yellow", 1.4, back=0.6, way=side)), 0.25),
            (18.2, glow("warm", 0.45), 1.8),
        ],
        beat=min(0.92, max(0.4, random.uniform(0.47, 0.5) / speed)),
        size=min(size, 1.05),
    )
    going = game.play(robot, "cyan")
    for beat in (5, 12.8):
        await game.at(beat)
        if going.done():
            return
        robot.say("[playful, questioning] Hmm?")
    await game.at(14.8)
    if not going.done():
        robot.say("[delighted] Yay!")
    await going
