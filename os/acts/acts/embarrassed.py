import random

from pai_act.flow import CURL, Flow, glow


def cheeks(beat, pixel):
    # The colour spreads from two hot cheeks until it takes over the face.
    distance = min(abs(pixel - 10), abs(pixel - 22))
    warmth = min(1, max(0, (1 + 3 * beat - distance) / 2))
    return (0.13 + 0.87 * warmth, 0.02, 0.22 + 0.13 * warmth)


async def embarrassed(robot, size=1.0, speed=1.0):
    """Startles, turns away and buries its blushing face, then peeks back with a squeak."""
    side = random.choice((-1, 1))
    caught = {"turn": -4 * side, "tilt": 6 * side, "shoulder": 9, "elbow": 15, "nod": 13}
    hidden = CURL | {"turn": 21 * side, "tilt": -14 * side}
    peek = {"turn": -7 * side, "tilt": 20 * side, "shoulder": -9, "elbow": -7, "nod": 10}
    duck = Flow(
        body=[
            (1, caught),
            (1.6, caught),
            (2.6, {"turn": 18 * side, "tilt": -10 * side, "shoulder": 6, "elbow": -3, "nod": -9}),
            (4, hidden),
            (5.7, hidden),
            (7.2, peek),
            (7.8, peek),
            (9, {"turn": 5 * side, "tilt": 9 * side, "shoulder": -6, "elbow": -12, "nod": -6}),
            (11.2, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.8, cheeks, 0.5),
            (3.5, glow((1, 0.02, 0.25)), 0.8),
            (4.5, glow("purple", 0.28), 1.6),
            (6.3, cheeks, 1.1),
            (7.5, glow("purple", 0.5), 1.7),
            (9.2, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.56, 0.61) / speed,
        size=size * random.uniform(0.96, 1.03),
    )
    ducking = duck.play(robot, "pink")
    if hasattr(robot, "say"):
        await duck.at(1.2)
        if ducking.done():
            return
        if side == 1:
            robot.say("[gasps, flustered] Oops!")
        else:
            robot.say("[gasps] Oh!")
        await duck.at(7.4)
        if ducking.done():
            return
        robot.say("[sheepish, tiny squeak] Eep!")
    await ducking
