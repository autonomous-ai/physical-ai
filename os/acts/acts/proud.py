import random

from pai_act.flow import Flow, breathe, burst, fill, over, run


async def proud(robot, size=1.0, speed=1.0):
    """Draws itself up breath by breath to its full height, lifts its chin, and turns slowly for everyone to see: proud."""
    side = random.choice((-1, 1))
    low = {"shoulder": -14, "elbow": -20, "nod": -12}
    half = {"shoulder": 2, "elbow": 6, "nod": -2}
    tall = {"shoulder": 23, "elbow": 31, "nod": 16}
    parade = Flow(
        body=[
            (1.5, low), (2.2, low),
            (3.8, half), (4.4, half),
            (6.6, tall), (7.4, tall),
            (9.4, tall | {"turn": 19 * side, "tilt": 9 * side}), (10.2, tall | {"turn": 19 * side, "tilt": 9 * side}),
            (13, tall | {"turn": -19 * side, "tilt": -9 * side}), (13.8, tall | {"turn": -19 * side, "tilt": -9 * side}),
            (15.6, tall | {"turn": 0, "tilt": 0, "nod": 10}),
            (18.4, {}),
        ],
        light=[
            (0, fill("orange", 5.5, level=1.0, back=0.12)),
            (6.2, over(burst("yellow", 4, low=0.55), run("white", 4, back=0.0)), 0.4),
            (14.4, breathe("warm", 0.5, 0.9), 2),
        ],
        beat=0.42 / speed,
        size=size,
    )  # fmt: skip
    going = parade.play(robot, "yellow")
    await parade.at(2.2)
    robot.say("[deep breath in] Hmmmm...")
    await parade.at(6.6)
    robot.say(random.choice(("[proud, grand] Ta-daa!", "[proud, beaming] Ahem!")))
    await going
