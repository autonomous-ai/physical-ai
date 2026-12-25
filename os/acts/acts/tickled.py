# Learned from: https://mixkit.co/free-stock-video/little-girl-lying-down-while-her-father-tickles-her-10461/
# 0–8 s, Mixkit, Mixkit Stock Video Free License.
import random

from pai_act.flow import CHIN_UP, Flow, burst, glow, over, run, twinkle


async def tickled(robot, size=1.0, speed=1.0):
    """Squeals, wriggles away from tickling fingers and kicks up once before going limp."""
    side = random.choice((-1, 1))
    flinch = {"turn": -16 * side, "tilt": 19 * side, "shoulder": -17, "elbow": -8, "nod": 15}
    wriggle = {"sway": 9, "throw": 1.2, "dip": 5}
    kick = CHIN_UP | {"turn": 10 * side, "tilt": -14 * side, "sway": 0, "dip": 0}
    fingers = over(glow("pink", 0.7), twinkle("yellow", high=1, beats=1.2, share=0.52))
    squirm = Flow(
        body=[
            (1.2, flinch),
            (2.5, flinch | wriggle | {"elbow": -15, "nod": -2}),
            (4, {"turn": -6 * side, "shoulder": 1, "elbow": 0, "tilt": 4 * side, "nod": 12}),
            (5.8, {"turn": 17 * side, "tilt": -18 * side, "shoulder": 13, "elbow": 14}),
            (7.6, {"nod": -7, "turn": 9 * side, "tilt": 2 * side, "elbow": 4}),
            (9.8, flinch | {"nod": 1}),
            (10.1, {"sway": 0, "dip": 0, "elbow": -6}),
            (12.1, kick),
            (12.4, kick),
            (14.4, {"turn": -7 * side, "tilt": 17 * side, "shoulder": -9, "elbow": -9, "nod": -16}),
            (15.7, {}),
        ],
        light=[
            (0, run("pink", 1.2, width=14, back=0.29, way=side)),
            (0.9, glow("yellow"), 0.3),
            (1.5, fingers, 0.5),
            (5.3, over(glow("yellow", 0.77), twinkle("pink", beats=1.2, share=0.55)), 0.6),
            (8, fingers, 0.6),
            (10.1, glow("pink"), 0.6),
            (11.7, over(glow("yellow"), burst("white", 1.5, start=16)), 0.6),
            (12.8, glow("pink", 0.45), 1.6),
            (14.6, glow("warm", 0.35)),
        ],
        beat=random.uniform(0.47, 0.49) / speed,
        size=size * random.uniform(0.93, 1.04),
    )
    going = squirm.play(robot, "pink")
    await squirm.at(1.3)
    robot.say("[high squeal] Eek!")
    await squirm.at(5.8)
    if random.choice((True, False)):
        robot.say("[laughing breathlessly] Hee hee! That tickles!")
    else:
        robot.say("[giggling] Ha ha! No tickling!")
    await squirm.at(12.3)
    robot.say("[laughs] Hah!")
    await going
