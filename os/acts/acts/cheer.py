import random

from pai_act.flow import Flow, burst, fill, glow, over, run


def confetti(side):
    # A broad wash of one colour reaches the table. Other colours race through it.
    colours = ((1, 0.12, 0.39), (0, 0.94, 1), (1, 0.79, 0), (0.14, 1, 0.24))

    def paint(beat, pixel):
        band = (pixel - side * int(beat * 15)) % 32
        main = int(beat * 1.65) % 4
        if band % 16 < 2:
            return (1, 1, 0.65)
        if band % 16 < 6:
            return colours[(main + 1 + band // 16) % 4]
        return colours[main]

    return paint


async def cheer(robot, size=1.0, speed=1.0):
    """Whoops once, crouches and leaps into a bouncing cheer with confetti whirling round its face."""
    side = random.choice((-1, 1))
    crouch = {"turn": -9 * side, "tilt": 14 * side, "shoulder": -14, "elbow": -23, "nod": -12}
    # At full extension tip the shade down to spill the colours onto the table.
    high = {"turn": 10 * side, "tilt": -21 * side, "shoulder": 24, "elbow": 29, "nod": -15}
    jump = Flow(
        body=[
            (1, {"turn": -6 * side, "tilt": 8 * side, "shoulder": -4, "elbow": -10, "nod": -8}),
            (2.3, {"turn": 10 * side, "tilt": -16 * side, "shoulder": 2, "elbow": 15, "nod": 10}),
            (4.1, crouch),
            (4.7, crouch),
            (6.2, {"turn": 3 * side, "tilt": -8 * side, "shoulder": 12, "elbow": 15, "nod": 5}),
            (7.1, high),
            (8.3, {"turn": -11 * side, "tilt": 15 * side, "shoulder": 20, "elbow": 10, "nod": -13}),
            (9.5, {"turn": 7 * side, "tilt": -12 * side, "shoulder": 11, "elbow": 24, "nod": 9}),
            (10.9, {"turn": -3 * side, "tilt": 7 * side, "shoulder": 1, "elbow": -3, "nod": -6}),
            (12.1, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.5, fill("orange", 1.9), 0.8),
            (2.1, burst("yellow", start=16), 0.3),
            (2.9, glow("orange", 0.18), 1.3),
            (4.7, fill("yellow", 2.3), 0.4),
            (6.85, confetti(side), 0.4),
            (9.7, over(run("yellow", 1.5, width=15, way=side), glow("orange", 0.5)), 1),
            (10.8, glow("warm", 0.4), 1.4),
        ],
        beat=random.uniform(0.55, 0.59) / speed,
        size=size * random.uniform(0.95, 1.02),
    )
    jumping = jump.play(robot, "yellow")
    if hasattr(robot, "say"):
        await jump.at(2.5)
        if jumping.done():
            return
        robot.say("[excited] Woo!")
        await jump.at(7.25)
        if jumping.done():
            return
        if side == 1:
            robot.say("[cheering, jubilant] Woo-hoo!")
        else:
            robot.say("[cheering, jubilant] Yaaay!")
    await jumping
