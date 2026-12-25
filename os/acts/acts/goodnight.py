import random

from pai_act.flow import CURL, Flow, breathe, fill, glow, over, twinkle


async def goodnight(robot, size=1.0, speed=1.0):
    """One last sleepy blink, then curls face down over its foot and snores as the last ember goes out."""
    side = random.choice((-1, 1))
    heavy = {"turn": -4 * side, "tilt": -6 * side, "nod": -6, "elbow": -9, "shoulder": -3}
    tucked = CURL | {"turn": -6 * side, "tilt": -11 * side}
    sleep = Flow(
        body=[
            (1.5, {"turn": 5 * side, "tilt": 9 * side, "nod": 7, "elbow": 6, "shoulder": 5}),
            (3, heavy),
            (3.8, heavy),
            (6.5, tucked),
            (7.4, tucked),
            (8.9, {"tilt": -8 * side, "shoulder": -3, "elbow": -26, "nod": -14}),
            (10.5, tucked),
            (12.6, tucked),
            (15, {}),
        ],
        light=[
            (0, over(breathe("warm", 0.45, 0.8, 3), twinkle("yellow", high=0.7))),
            (1.5, fill("orange", 1.4, down=True), 0.9),
            (3, breathe("warm", 0.15, 0.55, 3), 1),
            (4.8, fill("orange", 2.1, level=0.5, back=0, down=True), 0.6),
            (7.3, breathe("orange", 0, 0.16, 3.2), 0.5),
            (10, glow("off"), 0.5),
        ],
        beat=random.uniform(0.47, 0.5) / speed,
        size=size * random.uniform(0.97, 1.04),
    )
    move = sleep.play(robot, "warm")
    await sleep.at(6.8)
    if hasattr(robot, "say"):
        if random.choice((False, True)):
            robot.say("[sleepy, snoring softly] Hnnn... zzz...")
        else:
            robot.say("[soft snore] Zzz... pfff...")
    await move
