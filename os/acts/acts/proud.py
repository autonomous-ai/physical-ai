import random

from pai_act.flow import CHIN_UP, Flow, breathe, fill, glow, over, twinkle


async def proud(robot, size=1.0, speed=1.0):
    """Stands small and modest, then swells and swells to its full height, chin to the sky and all in gold, and looks down its nose at you."""
    side = random.choice((-1, 1))
    gold = (1.0, 0.62, 0.05)
    small = {"shoulder": -8, "elbow": -20, "nod": -9, "turn": -10 * side, "tilt": -8 * side}
    grand = CHIN_UP | {"shoulder": 19}
    swell = Flow(
        body=[
            (2, small), (3, small),
            (5, small | {"elbow": -4, "shoulder": 2, "nod": 0, "turn": 0, "tilt": 0}),  # a first breath in
            (8, grand | {"turn": 17 * side, "tilt": 7 * side}), (10.6, grand | {"turn": 17 * side, "tilt": 7 * side}),  # held
            (12.4, grand | {"nod": -10, "turn": -4 * side, "tilt": 15 * side}), (13.8, grand | {"nod": -10, "turn": -4 * side, "tilt": 15 * side}),
            (17, {}),
        ],
        light=[
            (0, glow(gold, 0.14)),
            (3.4, fill(gold, 4.6, level=1.0, back=0.10), 0.5),
            (8, over(glow(gold, 0.95), twinkle("white", low=0.0, high=1.0, beats=2.5, share=0.3)), 0.6),
            (12, breathe(gold, 0.35, 0.7, 5), 2),
        ],
        beat=0.44 / speed,
        size=size,
    )  # fmt: skip
    going = swell.play(robot, "yellow")
    await swell.at(3.4)
    robot.say("[breathes in deeply]")
    await swell.at(8)
    robot.say(random.choice(("[grand, very proud, drawn out] Mmmm-HMM!", "[grand, posh, very proud] Ta-daaah!")))
    await swell.at(12.6)
    robot.say("[smug, short] Hmph.")
    await going
