import random

from pai_act.flow import Flow, breathe, burst, glow, over, run, twinkle


async def wow(robot, size=1.0, speed=1.0):
    """Draws in, opens a bright halo in astonishment and floats closer for a look."""
    side = random.choice((-1, 1))
    breath = {"turn": 7 * side, "shoulder": 5, "elbow": -7, "nod": -6, "tilt": -5 * side}
    wonder = {"turn": -11 * side, "shoulder": 2, "elbow": 28, "nod": 13, "tilt": 13 * side}
    rise = Flow(
        body=[
            (1.25, breath), (2, breath),
            (4, wonder), (5, {"nod": 15, "tilt": 9 * side}),
            (8, {"turn": 3 * side, "shoulder": 17, "elbow": 12, "nod": 10, "tilt": -8 * side}),
            (9, {"tilt": -5 * side}), (11.5, {}),
        ],
        light=[
            (0, run("yellow", beats=2, way=side, back=0.12)),
            (2, run("white", beats=1.7, width=25, back=0.25, way=side), 0.25),
            (3.65, burst("white", 3, low=0.65), 0.15),
            (5, over(breathe("white", 0.5, 1), twinkle("yellow", low=0.38)), 0.8),
            (6, breathe("warm", 0.4, 0.95), 2),
            (9.5, glow("warm", 0.35), 1.8),
        ],
        beat=random.uniform(0.46, 0.51) / speed, size=size * random.uniform(0.94, 1.05),
    )
    move = rise.play(robot, "white")
    await rise.at(3.45)
    if move.done():
        return
    robot.say(random.choice(("[gasps] Wow!", "[gasps] Whoa...")))
    await move
