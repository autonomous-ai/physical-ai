import random

from pai_act.flow import Flow, breathe, burst, glow, halves, over, run, twinkle


async def cheeky(robot, size=1.0, speed=1.0):
    """Turns away, peeks back to give you a wink, then shakes all over with a cheeky giggle."""
    side = random.choice((-1, 1))
    aside = {"turn": -21 * side, "tilt": 15 * side, "shoulder": -20, "elbow": -23, "nod": -10}
    peek = {"turn": 10 * side, "tilt": -25 * side, "shoulder": 16, "elbow": 9, "nod": 15}
    lit, shut = glow("yellow"), glow("off")
    wink = halves(lit, shut) if side > 0 else halves(shut, lit)
    tease = Flow(
        body=[
            (2, aside),
            (2.7, aside),
            (5.2, peek),
            (7.1, peek),
            (8.5, {"turn": 0, "tilt": 0, "shoulder": -4, "elbow": 1, "nod": 1}),
            (9.6, {"sway": 10, "dip": 4}),
            (11.6, {"shoulder": 7, "elbow": 20, "nod": 10, "sway": 10, "dip": 4}),
            (13, {"sway": 0, "dip": 0, "turn": 6 * side, "tilt": -8 * side, "elbow": 12}),
            (15, {}),
        ],
        light=[
            (0, run("orange", 3, back=0.18, width=14, way=side)),
            (3, lit, 2),
            (5.5, wink, 0.25),
            (7, over(burst("yellow"), twinkle("white", beats=1.6)), 0.2),
            (8.3, over(run("orange", 1.8, back=0.38, way=side), twinkle("yellow", beats=1.6))),
            (12, breathe("warm", 0.35, 0.85, beats=2.5)),
            (14, glow("warm", 0.35)),
        ],
        beat=random.uniform(0.43, 0.48) / speed,
        size=size * random.uniform(0.93, 1.05),
    )
    going = tease.play(robot, "yellow")
    if random.choice((True, False)):
        await tease.at(5.6)
        robot.say("[teasing whisper] Psst!")
    await tease.at(8.9)
    robot.say("[giggles] Hee hee hee!")
    await going
