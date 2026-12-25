import random

from pai_act.flow import Flow, burst, glow, over


def clover(side, grown=False):
    # Each excursion from the centre leaves another green leaf behind.
    def paint(beat, pixel):
        leaf, edge = divmod((side * pixel) % 32, 8)
        opens = -1 if grown else (2, 6, 4, 0)[leaf]
        green = min(1, max(0, beat - opens)) if 0 < edge < 7 else 0
        return (0.04 * green, 0.06 + 0.94 * green, 0.18 * green)

    return paint


async def good_luck(robot, size=1.0, speed=1.0):
    """Traces a four-leaf clover in green and sends it off with a hopeful nod."""
    side = random.choice((-1, 1))
    centre = {"turn": 0, "tilt": 0, "shoulder": 0, "elbow": 2, "nod": 1}
    high = {"shoulder": 10, "elbow": 15, "nod": 8}
    low = {"shoulder": -11, "elbow": -15, "nod": -8}
    left = {"turn": -14 * side, "tilt": 18 * side}
    right = {"turn": 14 * side, "tilt": -18 * side}
    wish = Flow(
        body=[
            (1, high | left),
            (2, centre),
            (3, high | right),
            (4, centre),
            (5, low | left),
            (6, centre),
            (7, low | right),
            (8, centre),
            (8.6, centre),
            (9.8, {"shoulder": 15, "elbow": 24, "nod": 13}),
            (10.8, {"shoulder": 6, "elbow": 8, "nod": -14}),
            (12.4, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.2, clover(side), 0.6),
            (9.4, over(clover(side, grown=True), burst("yellow", 1.6)), 0.3),
            (10.1, clover(side, grown=True), 0.6),
            (11, glow("warm", 0.4), 1.5),
        ],
        beat=random.uniform(0.56, 0.59) / speed,
        size=size * random.uniform(0.94, 1.02),
    )
    sending = wish.play(robot, "green")
    if hasattr(robot, "say"):
        await wish.at(8.9)
        if sending.done():
            return
        if side == 1:
            robot.say("[warmly, encouraging] Mm-hmm!")
        else:
            robot.say("[soft, hopeful] Mwah!")
    await sending
