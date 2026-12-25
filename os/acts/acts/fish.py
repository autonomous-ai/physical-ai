import math
import random

from pai_act.flow import CHIN_UP, COIL, Flow, burst, fill, over


async def fish(robot, size=1.0, speed=1.0):
    """Swims below the surface, pops out in a splash of white and turquoise, then slips back under."""

    def bubbles(t, pixel):
        # Two streams travel from the bottom of the ring to the surface, out of step.
        height = abs(16 - pixel)
        rise = (t / 2.4 + (0.5 if pixel < 16 else 0)) % 1
        foam = max(0, 1 - abs(height - (20 * rise - 2)) / 3)
        water = 0.7 + 0.25 * math.sin(math.pi * (t / 2 + pixel / 16))
        return (foam * 0.8, water * 0.65 + foam * 0.5, water + foam * 0.4)

    side = random.choice((-1, 1))
    glide = {"shoulder": -10, "elbow": -14, "nod": 5, "sway": 14, "throw": 0.3, "side": 1.8}
    deep = COIL | {"sway": 0, "tilt": 9 * side, "turn": -8 * side}
    swim = Flow(
        body=[
            (1, glide | {"sway": 8 * side}),
            (3, glide | {"sway": 14 * side, "shoulder": -3, "elbow": -4}),
            (5.8, glide | {"sway": 14 * side, "nod": 2}),
            (7.5, deep), (8.1, deep),
            (11.2, CHIN_UP | {"turn": 9 * side, "tilt": -18 * side}),
            (11.7, {"nod": 14}),
            (14.7, COIL | {"turn": -9 * side, "tilt": 14 * side, "nod": -6}),
            (16.7, {}),
        ],
        light=[
            (0, bubbles), (6.4, fill("blue", 1.5, down=True, back=0.38), 0.9),
            (8.3, fill("cyan", 2.7), 0.5), (11, over(burst("white", 2.2), bubbles), 0.3),
            (12.3, bubbles, 1), (14, fill("blue", 2.8, down=True, back=0.35), 0.7),
        ],
        beat=random.uniform(0.435, 0.46) / speed, size=size * random.uniform(0.93, 1),
    )
    going = swim.play(robot, "blue")
    await swim.at(2.7)
    if side > 0:
        robot.say("[bubbly] Blub, blub, blub.")
    else:
        robot.say("[gurgling, playful] Blub blub.")
    await swim.at(11.4)
    robot.say("[high and playful] Bloop!")
    await swim.at(14.5)
    robot.say("[bubbling softly] Blub...")
    await going
