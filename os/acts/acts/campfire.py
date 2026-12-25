import random

from pai_act.flow import Flow, breathe, burst, fill, over, run, twinkle


async def campfire(robot, size=1.0, speed=1.0):
    """Smoulders low, flares up in a gust, sheds golden sparks and sinks to glowing coals."""
    wind = random.choice((-1, 1))
    coals = {"turn": -6 * wind, "tilt": 5 * wind, "shoulder": -18, "elbow": -24, "nod": -12}
    embers = over(breathe("red", 0.35, 0.8), twinkle((1, 0.14, 0), beats=2.8, share=0.28))
    sparks = twinkle("yellow", low=0, high=1, beats=2, share=0.22)
    fire = Flow(
        body=[
            (2, coals),
            (2.8, coals),
            (4.2, {"turn": 8 * wind, "tilt": -10 * wind, "shoulder": -3, "elbow": -2, "nod": 9}),
            (5.2, {"turn": -5 * wind, "tilt": 5 * wind, "shoulder": -10, "elbow": -13, "nod": -5}),
            (7.7, {"turn": 9 * wind, "tilt": -6 * wind, "shoulder": 21, "elbow": 30, "nod": 15,
                   "sway": 9 * wind, "throw": 0.7, "side": 1.3}),
            (9.5, {"turn": 0, "shoulder": 4, "elbow": 6, "nod": 1, "sway": 6 * wind}),
            (10.6, {"shoulder": 13, "elbow": 20, "nod": 13}),
            (13, coals | {"sway": 0}),
            (15, {}),
        ],
        light=[
            (0, embers),
            (2.8, over(fill("orange", 1.5, back=0.3), sparks), 0.55),
            (4.3, embers, 0.85),
            (5.3, over(fill("yellow", 2.4), twinkle("red", low=0.65)), 0.6),
            (7.5, over(burst("yellow", 2, start=16), run("orange", 2, way=wind), sparks), 0.28),
            (8.6, over(breathe("orange", 0.5, 1), sparks), 0.7),
            (11, embers, 1.8),
            (13.2, breathe("warm", 0.32, 0.65), 1.8),
        ],
        beat=random.uniform(0.45, 0.49) / speed,
        size=size,
    )
    going = fire.play(robot, "orange")
    await fire.at(1.6)
    if going.done():
        return
    robot.say("[quiet crackling] Krrr, tik tik.")
    await fire.at(5.8)
    if going.done():
        return
    robot.say("[breathy, swelling] Fwoooosh!")
    await fire.at(10.4)
    if going.done():
        return
    robot.say("[soft pop] Plip!")
    await going
