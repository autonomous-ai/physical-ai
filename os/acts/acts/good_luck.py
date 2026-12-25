import random

from pai_act.flow import LEAN, Flow, fill, glow, halves, over, twinkle


async def good_luck(robot, size=1.0, speed=1.0):
    """Leans close, winks with half the ring and sends up a shower of lucky stars."""
    side = random.choice((-1, 1))
    close = LEAN | {"shoulder": 19, "elbow": 2, "turn": 4 * side, "tilt": -6 * side}
    wink = close | {"tilt": -22 * side}
    lit, dark = glow("yellow"), glow("off")
    blink = halves(lit, dark) if side == 1 else halves(dark, lit)
    stars = over(fill((0.12, 1, 0.32), 1.9), twinkle("yellow", beats=1.7, share=0.24))
    wish = Flow(
        body=[
            (1.2, {"turn": -7 * side, "tilt": 11 * side, "shoulder": -6, "elbow": -5, "nod": 4}),
            (3.2, close),
            (3.8, close),
            (4.6, wink),
            (5.1, wink),
            (5.9, close),
            (7.8, {"turn": -5 * side, "tilt": 9 * side, "shoulder": 16, "elbow": 27, "nod": 13}),
            (8.6, {"turn": -4 * side, "tilt": 7 * side, "shoulder": 14, "elbow": 25, "nod": 12}),
            (10.5, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (1.4, lit, 1.9),
            (4.2, blink, 0.45),
            (5.55, lit, 0.3),
            (5.9, stars, 0.5),
            (7.7, over(glow((0.12, 1, 0.32)), twinkle("yellow", high=1, beats=1.4)), 0.3),
            (8.5, twinkle("yellow", beats=2), 0.9),
            (9.3, glow("warm", 0.4), 1.4),
        ],
        beat=random.uniform(0.55, 0.59) / speed,
        size=size * random.uniform(0.95, 1.03),
    )
    sending = wish.play(robot, "yellow")
    if hasattr(robot, "say"):
        await wish.at(4.8)
        if sending.done():
            return
        robot.say("[encouraging whisper] Fingers crossed!")
        await wish.at(8)
        if sending.done():
            return
        if side == 1:
            robot.say("[bright, bell-like] Ting!")
        else:
            robot.say("[bright, bell-like] Ding!")
    await sending
