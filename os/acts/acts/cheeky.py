import random

from pai_act.flow import Flow, breathe, burst, glow, halves, over, run, twinkle


async def cheeky(robot, size=1.0, speed=1.0):
    """Steals a sideways glance, winks with half the pink ring and bounces back with a giggle."""
    side = random.choice((-1, 1))
    aside = {"turn": -14 * side, "tilt": 14 * side, "shoulder": -9, "elbow": -14, "nod": -4}
    high = {"turn": 7 * side, "tilt": -29 * side, "shoulder": 5, "elbow": 15, "nod": 14}
    blush, shut = glow("pink"), glow("off")
    wink = halves(blush, shut) if side > 0 else halves(shut, blush)
    tease = Flow(
        body=[
            (2, aside),
            (2.8, aside),
            (5, high),
            (5.8, high),
            (7.5, {"turn": -3 * side, "tilt": 2 * side, "shoulder": -4, "elbow": 1, "nod": -4, "sway": 3, "dip": 4}),
            (9, {"turn": 4 * side, "tilt": -14 * side, "shoulder": 6, "elbow": 12, "nod": 10, "sway": 0, "dip": 0}),
            (11, {}),
        ],
        light=[
            (0, run("purple", 3, back=0.22, width=14, way=side)),
            (2.8, blush, 1.7),
            (4.9, wink, 0.35),
            (5.9, over(burst("pink"), twinkle("white", beats=1.6)), 0.3),
            (8, breathe("pink", 0.35, 0.85, beats=2.5)),
            (9.8, glow("warm", 0.35)),
        ],
        beat=random.uniform(0.42, 0.46) / speed,
        size=size * random.uniform(0.92, 1.04),
    )
    going = tease.play(robot, "pink")
    if random.choice((True, False)):
        await tease.at(2)
        if going.done():
            return
        robot.say("[teasing] Oh?")
    await tease.at(5.9)
    if going.done():
        return
    robot.say("[giggles] Hee hee!")
    await going
