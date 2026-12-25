# Learned from: https://commons.wikimedia.org/wiki/File:Betta_fish_in_aquarium.webm
# Seconds 12–19, by FalkinsOG, CC BY-SA 4.0 (https://creativecommons.org/licenses/by-sa/4.0/).
# A new gesture from the betta's timing. Half-second beats: glide, sink at 2,
# fan the tail at 4, hang at 7, dart to the surface at 9–10, then turn back under.
import random

from pai_act.flow import CHIN_UP, Flow, burst, fill, over, run


async def fish(robot, size=1.0, speed=1.0):
    """Swims in blue S-curves, fans its tail, then darts up for a bubble and slips back under."""
    side = random.choice((-1, 1))
    sweep = {"sway": 18 * side, "side": 1.9, "throw": 0.25}
    hover = {"shoulder": -8, "elbow": -14, "turn": -11 * side, "tilt": 16 * side, "nod": -6, "sway": 0}
    stream = over(run("cyan", 3.8, width=14, way=side, back=0.37),
                  run("blue", 1.9, width=11, way=-side, back=0.75))
    swim = Flow(
        body=[
            (1.1, sweep | {"elbow": 8, "shoulder": 5, "nod": 2}),
            (3, {"shoulder": 0, "elbow": -5, "nod": -6}),
            (5, {"shoulder": -6, "elbow": -10, "nod": 3}),
            (6.8, hover), (7.5, hover),
            (9.9, CHIN_UP | {"turn": 17 * side, "tilt": -18 * side}),
            (10.6, {"nod": 11}), (12.7, hover), (14.4, {}),
        ],
        light=[
            (0, stream), (5, fill("cyan", 1.7, back=0.4), 0.9),
            (7, stream, 0.9), (9.7, over(burst("white", 1.2), stream), 0.35),
            (10.7, run("cyan", 1, width=16, back=0.65, way=-side), 0.4),
            (12.5, stream, 1.2),
        ],
        beat=random.uniform(0.46, 0.49) / speed, size=size * random.uniform(0.94, 1),
    )
    going = swim.play(robot, "blue")
    await swim.at(2.9)
    robot.say("[gurgling, playful] Blub blub.")
    await swim.at(10.1)
    if side > 0:
        robot.say("[high, bubbly] Bloop!")
    else:
        robot.say("[delighted, bubbling] Blip!")
    await swim.at(11.7)
    robot.say("[watery, soft] Plop!")
    await going
