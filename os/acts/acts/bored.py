import random

from pai_act.flow import Flow, breathe, glow, run


async def bored(robot, size=1.0, speed=1.0):
    """Slouches in pale light, looks slowly from side to side and sinks with a long, bored sigh."""
    side = random.choice((-1, 1))
    pale = (0.8, 0.88, 0.95)
    slouch = {"shoulder": -11, "elbow": -25, "nod": 5, "tilt": 19 * side, "turn": 20 * side}
    idle = Flow(
        body=[
            (2.5, slouch),
            (4, slouch),
            (8.5, {"turn": -21 * side, "tilt": 12 * side, "nod": 10}),
            (9, {"turn": -21 * side}),
            (11.5, {"shoulder": -21, "elbow": -30, "nod": -9, "tilt": 19 * side}),
            (13.5, {"turn": -14 * side}),
            (16, {}),
        ],
        light=[
            (0, glow(pale, 0.65)),
            (0.5, breathe(pale, 0.32, 0.55, 6), 2),
            (4, run(pale, 11, width=14, back=0.21, way=-side), 1.2),
            (9, glow(pale, 0.18), 2.6),
            (13, glow("warm", 0.46), 3),
        ],
        beat=random.uniform(0.44, 0.48) / speed,
        size=min(size, 1.1),
    )
    going = idle.play(robot, "white")
    await idle.at(9)
    if going.done():
        return
    if side > 0:
        robot.say("[bored, long sigh] Haaaaah.")
    else:
        robot.say("[bored, drawn out] Uhhhhhh.")
    await going
