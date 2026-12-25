import random

from pai_act.flow import Flow, breathe, fill


async def giraffe(robot, size=1.0, speed=1.0):
    """Grazes low, stretches a long spotted neck and tugs two green leaves from the treetop."""
    side = random.choice((-1, 1))
    graze = {"turn": -13 * side, "tilt": 15 * side, "shoulder": -21, "elbow": -26, "nod": -15}
    tall = {"turn": 16 * side, "tilt": -11 * side, "shoulder": 7, "elbow": 31, "nod": 16}
    # Leave the neck at full stretch while the muzzle does the picking.
    tug = {"turn": 9 * side, "tilt": -2 * side, "elbow": 26, "nod": 5}
    gold = fill("yellow", 3.4, level=1, back=0.25)

    def spots(beat, i):
        return (0.35, 0.08, 0) if i % 8 in (0, 1, 5) else gold(beat, i)

    def leaf(beat, i):
        # A mouthful of green at the top of the ring vanishes between bites.
        if abs((i - side * 3 + 16) % 32 - 16) < 6 - 4 * beat:
            return 0.06, 1, 0.08
        return spots(4, i)

    neck = Flow(
        body=[
            (2, graze),
            (2.7, graze),
            (4.4, {"turn": 4 * side, "tilt": -6 * side, "shoulder": 0, "elbow": 2, "nod": 10}),
            (6.4, tall),
            (7.1, tall),
            (8.1, tug),
            (9.1, tall),
            (10.1, tug),
            (11.4, {"turn": -2 * side, "tilt": 12 * side, "elbow": 28, "nod": 14}),
            (14, {}),
        ],
        light=[
            (0, breathe("orange", 0.45, 0.85)),
            (2.6, spots, 0.6),
            (7.2, leaf, 0.22),
            (8.4, spots, 0.55),
            (9.2, leaf, 0.22),
            (10.5, spots, 0.6),
            (11.4, breathe("warm", 0.4, 0.85), 2),
        ],
        beat=random.uniform(0.47, 0.51) / speed,
        size=size,
    )
    going = neck.play(robot, "yellow")
    await neck.at(5)
    if going.done():
        return
    robot.say("[curious, rising] Ooooh?")
    await neck.at(7.4)
    if going.done():
        return
    robot.say("[playful, chewing] Nom, nom.")
    await going
