import random

from pai_act.flow import Flow, breathe, fill, glow, halves


async def lonely(robot, size=1.0, speed=1.0):
    """Looks for company on both sides, then folds around one last blue point of light."""
    side = random.choice((-1, 1))
    left = breathe("cyan", 0.1, 0.9, beats=5)
    right = breathe("blue", 0.12, 0.75, beats=7)
    listening = {"turn": -19 * side, "tilt": 16 * side, "shoulder": 10, "elbow": 17, "nod": 10}
    alone = Flow(
        body=[
            (2, {"turn": 18 * side, "tilt": -12 * side, "shoulder": 5, "elbow": 10, "nod": 8}),
            (3.2, {"turn": 20 * side, "elbow": 6, "nod": 1}),
            (5.8, listening),
            (7.2, listening),
            (9.5, {"turn": 0, "tilt": 2 * side, "shoulder": -6, "elbow": -7, "nod": -4}),
            (11.4, {"turn": 6 * side, "tilt": -16 * side, "shoulder": -17, "elbow": -25, "nod": -16}),
            (12.8, {"elbow": -21, "nod": -13}),
            (15.8, {}),
        ],
        light=[
            (0, halves(left, right) if side > 0 else halves(right, left)),
            (5.5, breathe("blue", 0.38, 0.9, beats=3)),
            (7.3, fill("blue", 5, down=True, level=0.9, back=0)),
            (11.7, lambda beat, i: (0, 0.45, 1) if i == 16 else (0, 0, 0)),
            (13.4, glow("off"), 2.4),
        ],
        beat=random.uniform(0.46, 0.49) / speed, size=size * random.uniform(0.94, 1.03),
    )
    move = alone.play(robot, "blue")
    await alone.at(1.3)
    robot.say(random.choice(("[tentative] Hello...?", "[softly] Anybody...?")))
    await alone.at(8.2)
    robot.say("[sighs] Oh.")
    await move
