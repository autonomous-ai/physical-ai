import random

from pai_act.flow import CHIN_UP, TALL, Flow, breathe, glow, over, run


async def proud(robot, size=1.0, speed=1.0):
    """Draws itself up to its full height, chin in the air, looks down its nose to one side and the other, and lifts it again: proud."""
    side = random.choice((-1, 1))
    gold = (1.0, 0.66, 0.08)
    chin = CHIN_UP | {"shoulder": 18}
    grand = over(glow(gold, 0.75), run("white", 7, width=5, back=0.0, way=side))
    parade = Flow(
        body=[
            (2.6, chin), (3.6, chin),
            (5.6, chin | {"turn": 20 * side}), (6.6, TALL | {"turn": 20 * side, "nod": -8, "tilt": 6 * side}), (7.4, TALL | {"turn": 20 * side, "nod": -8, "tilt": 6 * side}),
            (8.6, chin | {"turn": 12 * side, "tilt": 0}),
            (11.8, chin | {"turn": -20 * side}), (13, TALL | {"turn": -20 * side, "nod": -8, "tilt": -6 * side}), (13.8, TALL | {"turn": -20 * side, "nod": -8, "tilt": -6 * side}),
            (15.8, CHIN_UP | {"shoulder": 20, "turn": 0, "tilt": 0}), (17, CHIN_UP | {"shoulder": 20, "turn": 0, "tilt": 0}),
            (19.6, {}),
        ],
        light=[(0, glow(gold, 0.75)), (2, grand, 1.5), (17, breathe(gold, 0.4, 0.75, 5), 1.5)],
        beat=0.44 / speed,
        size=size,
    )  # fmt: skip
    going = parade.play(robot, "yellow")
    await parade.at(2.2)
    robot.say(random.choice(("[haughty, pleased] Hmph!", "[proud, posh] Ahem.")))
    await parade.at(15.6)
    robot.say("[smug, delighted] Mm-hm!")
    await going
