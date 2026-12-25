import random

from pai_act.flow import Flow, breathe, burst, glow, halves, over, run


async def tickled(robot, size=1.0, speed=1.0):
    """Squirming and giggling, dodges a tickle that runs from cheek to cheek in pink."""
    side = random.choice((-1, 1))
    flinch = {"turn": 9 * side, "tilt": -18 * side, "shoulder": -7, "elbow": -12, "nod": -9}
    cheek = breathe("pink", 0.2, 0.95, 2)
    shadow = glow("pink", 0.08)
    left, right = (cheek, shadow) if side == 1 else (shadow, cheek)
    giggle = Flow(
        body=[
            (1.6, flinch),
            (2.3, flinch),
            (
                3.9,
                {
                    "turn": 10 * side,
                    "tilt": -9 * side,
                    "shoulder": 4,
                    "elbow": 10,
                    "nod": 11,
                    "sway": 4,
                    "side": 1.5,
                },
            ),
            (5, {"turn": 0, "tilt": 0, "shoulder": -4, "elbow": -4, "nod": -5, "dip": 4}),
            (6.7, {"turn": -12 * side, "tilt": 16 * side, "shoulder": 9, "elbow": 18, "nod": 12}),
            (8.2, {"turn": -5 * side, "tilt": 6 * side, "shoulder": -4, "elbow": -5, "nod": -6}),
            (9.5, {"turn": 8 * side, "tilt": -12 * side, "shoulder": 4, "elbow": 8, "nod": 7, "dip": 0}),
            (10.8, {"turn": 4 * side, "tilt": -6 * side, "shoulder": -2, "elbow": -4, "nod": -4, "sway": 0}),
            (12.5, {}),
        ],
        light=[
            (0, halves(left, right)),
            (2.2, run("pink", 2.8, width=11, back=0.15, way=side), 0.6),
            (4, halves(right, left), 1),
            (5.6, over(burst("pink", 2, start=16 - 8 * side), run("pink", 2.7, way=-side)), 0.3),
            (8, halves(left, right), 1.2),
            (10, glow("warm", 0.25), 2.5),
        ],
        beat=random.uniform(0.41, 0.45) / speed,
        size=size * random.uniform(0.91, 1.04),
    )
    move = giggle.play(robot, "pink")
    await giggle.at(2.5)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[giggles] Hee hee!")
        else:
            robot.say("[laughs] Ahaha!")
    await move
