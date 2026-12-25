import random

from pai_act.flow import Flow, breathe, fill, glow, over, twinkle


async def goodnight(robot, size=1.0, speed=1.0):
    """Nods goodnight, nestles its head sideways as the warm light goes out and rests in the dark."""
    side = random.choice((-1, 1))
    glance = {"turn": 4 * side, "tilt": -6 * side, "nod": 4, "elbow": 2, "shoulder": 0}
    pillow = {"turn": -9 * side, "tilt": -26 * side, "nod": -15, "elbow": -27, "shoulder": -23}
    tuck = Flow(
        body=[
            (1.5, {"turn": 6 * side, "tilt": -9 * side, "nod": 9, "elbow": 7, "shoulder": 4}),
            (2.8, {"turn": 8 * side, "tilt": -4 * side, "nod": -11, "elbow": -8, "shoulder": -4}),
            (4, glance),
            (4.7, glance),
            (8.2, pillow),
            (9.5, {"turn": -8 * side, "tilt": -22 * side, "nod": -11, "elbow": -23, "shoulder": -21}),
            (11, pillow),
            (14, {}),
        ],
        light=[
            (0, over(breathe("warm", 0.3, 0.75, 3), twinkle("yellow", high=0.65))),
            (1.6, fill("orange", 1, down=True), 0.8),
            (2.8, fill("warm", 1.3, level=0.65), 0.6),
            (4.8, fill("warm", 3.2, level=0.65, back=0.01, down=True), 0.5),
            (8, breathe("orange", 0.01, 0.11, 3), 0.5),
            (10.8, glow("off"), 0.6),
            (12.5, glow("warm", 0.24), 1.8),
        ],
        beat=random.uniform(0.48, 0.52) / speed,
        size=size * random.uniform(0.92, 1.04),
    )
    move = tuck.play(robot, "warm")
    await tuck.at(4.5)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[sleepy, whispers] Shhh...")
        else:
            robot.say("[sleepy, soft] Mmm...")
    await move
