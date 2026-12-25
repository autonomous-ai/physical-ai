import random

from pai_act.flow import CURL, TALL, Flow, burst, glow, over, run, twinkle


def wish(beat, pixel):
    # Two trails meet at the very bottom and hold one point of light.
    distance = abs(pixel - 16)
    spread = max(0, 16 - beat * 5)
    tip = max(0, 1 - abs(distance - spread) / 1.8)
    gold = 0.56 if distance < spread else 0
    return (max(tip, gold), max(tip, gold * 0.56), tip * 0.39)


async def good_luck(robot, size=1.0, speed=1.0):
    """Curls around one tiny wish, then springs tall and sends a lucky green spark racing round the ring."""
    side = random.choice((-1, 1))
    low = CURL | {"turn": -9 * side, "tilt": 15 * side}
    high = TALL | {"turn": 6 * side, "tilt": -9 * side, "nod": 4}
    sparkle = over(glow("green", 0.8), run("yellow", 1.1, width=9, way=side))
    luck = Flow(
        body=[
            (1, {"turn": 9 * side, "tilt": -12 * side, "shoulder": 6, "elbow": 4, "nod": 5}),
            (2.5, {"turn": -4 * side, "tilt": 6 * side, "shoulder": 4, "elbow": -16, "nod": -12}),
            (3.7, low),
            (5, low),
            (7.5, high),
            (8.1, high),
            (9.2, {"turn": -3 * side, "tilt": 11 * side, "shoulder": 12, "elbow": 14, "nod": 6}),
            (10.9, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.5, wish, 0.7),
            (5, run("yellow", 1.25, width=4, back=0.01, way=side), 0.5),
            (6.3, run("green", 1.25, width=13, back=0.24, way=side), 0.6),
            (7.25, over(sparkle, burst("green", 2)), 0.4),
            (8, sparkle, 0.7),
            (8.9, twinkle("green", beats=1.8), 0.5),
            (9.6, glow("warm", 0.4), 1.4),
        ],
        beat=random.uniform(0.58, 0.62) / speed,
        size=size * random.uniform(0.96, 1.02),
    )
    sending = luck.play(robot, "green")
    if hasattr(robot, "say"):
        await luck.at(3.9)
        if sending.done():
            return
        robot.say("[hopeful whisper] Fingers crossed!")
        await luck.at(7.7)
        if sending.done():
            return
        if side == 1:
            robot.say("[bright, bell-like] Ting!")
        else:
            robot.say("[bright, bell-like] Ding!")
    await sending
