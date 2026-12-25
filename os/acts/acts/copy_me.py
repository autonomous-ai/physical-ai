import random

from pai_act.flow import Flow, breathe, fill, glow, over, run


async def copy_me(robot, size=1.0, speed=1.0):
    """Offers a high pose and a low one, facing you in green after each to wait for you to copy it."""
    side = random.choice((-1, 1))
    high = {"shoulder": 12, "elbow": 26, "nod": 10, "turn": 15 * side, "tilt": -25 * side}
    low = {"shoulder": -18, "elbow": -24, "nod": -10, "turn": -15 * side, "tilt": 25 * side}
    watch = {"shoulder": 11, "elbow": 5, "nod": 16, "turn": 0, "tilt": 0}
    your_turn = breathe("green", 0.45, 0.94, beats=4)
    game = Flow(
        body=[
            (2, high),
            (3.5, high),
            (5.5, watch),
            (10, watch),
            (12.5, low),
            (14, low),
            (16.5, watch),
            (21, watch),
            (23, {}),
        ],
        light=[
            (0, over(run("pink", way=side), glow("pink", 0.65))),
            (4, fill("green", 1.6, back=0.25), 0.6),
            (5.5, your_turn),
            (10, over(run("cyan", way=-side), glow("cyan", 0.65)), 0.6),
            (15, fill("green", 1.6, back=0.25), 0.6),
            (16.5, your_turn),
            (21, glow("warm", 0.45), 2),
        ],
        beat=min(0.81, random.uniform(0.49, 0.54) / speed),
        size=min(size, 1.05),
    )
    going = game.play(robot, "green")
    for beat in (5.5, 16.5):
        await game.at(beat)
        if going.done():
            return
        if side > 0:
            robot.say("[playful, questioning] Hmm?")
        else:
            robot.say("[encouraging, rising pitch] Mm-hmm?")
    await going
