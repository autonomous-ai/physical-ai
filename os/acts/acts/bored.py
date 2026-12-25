import random

from pai_act.flow import COIL, Flow, fill, glow, run


async def bored(robot, size=1.0, speed=1.0):
    """Rolls its head in a lazy circle, slumps with a bored sigh as the light drains away and slowly looks up."""
    side = random.choice((-1, 1))
    pale = (0.74, 0.88, 1)
    low = COIL | {"nod": -17, "tilt": -8 * side, "turn": 0}
    idle = Flow(
        body=[
            (1.8, {"shoulder": -6, "elbow": -9, "turn": 20 * side, "tilt": 18 * side, "nod": -3}),
            (3.8, {"shoulder": -9, "elbow": 3, "turn": 0, "tilt": 0, "nod": 17}),
            (5.8, {"shoulder": -6, "elbow": -9, "turn": -20 * side, "tilt": -18 * side, "nod": 0}),
            (7.7, {"shoulder": 5, "elbow": -18, "turn": 0, "tilt": 0, "nod": -14}),
            (9, {"shoulder": -1, "elbow": -12, "turn": 12 * side, "tilt": 15 * side, "nod": 1}),
            (11.4, low),
            (12.4, low),
            (14.5, {"elbow": -15, "nod": 17, "tilt": 0}),
            (16.5, {}),
        ],
        light=[
            (0, run(pale, 7.8, width=17, back=0.25, way=side)),
            (7.7, glow("warm", 0.68), 1.2),
            (9, fill("warm", 2.3, level=0.68, back=0.06, down=True), 0.2),
            (12.4, fill("warm", 3.8, level=0.48, back=0.06), 0.4),
        ],
        beat=random.uniform(0.44, 0.465) / speed,
        size=min(size, 1.05),
    )
    going = idle.play(robot)
    await idle.at(9)
    if not going.done():
        robot.say("[bored, long sigh] Uhhhhhh...")
    await going
