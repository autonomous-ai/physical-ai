import random

from pai_act.flow import Flow, breathe, glow


def cheeks(beat, pixel):
    # A blush starts just below the eyes on each side and spreads inwards.
    distance = min(abs(pixel - 10), abs(pixel - 22))
    warmth = min(1, max(0, (1 + 2 * beat - distance) / 2))
    return (0.14 + 0.86 * warmth, 0.03, 0.04 + 0.22 * warmth)


async def embarrassed(robot, size=1.0, speed=1.0):
    """Starts in surprise, blushes pink, steals a glance and ducks even lower."""
    side = random.choice((-1, 1))
    caught = {"turn": -4 * side, "tilt": 6 * side, "shoulder": 9, "elbow": 15, "nod": 13}
    duck = Flow(
        body=[
            (1, caught),
            (1.8, caught),
            (3.5, {"turn": 17 * side, "tilt": -17 * side, "shoulder": -9, "elbow": -13, "nod": -11}),
            (4.7, {"turn": 15 * side, "tilt": -19 * side, "shoulder": -10, "elbow": -14, "nod": -9}),
            (5.8, {"turn": side, "tilt": 4 * side, "shoulder": -4, "elbow": -3, "nod": 4}),
            (7.4, {"turn": 16 * side, "tilt": -18 * side, "shoulder": -17, "elbow": -26, "nod": -15}),
            (8.4, {"turn": 12 * side, "tilt": -11 * side, "shoulder": -14, "elbow": -21, "nod": -10}),
            (9.2, {"turn": 15 * side, "tilt": -15 * side, "shoulder": -16, "elbow": -24, "nod": -12}),
            (10.8, {"turn": 7 * side, "tilt": -7 * side, "shoulder": -6, "elbow": -8, "nod": -5}),
            (12.5, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.7, cheeks, 0.7),
            (4, breathe("pink", 0.26, 0.78, beats=3), 1.4),
            (5.6, cheeks, 0.6),
            (7.1, glow((1, 0.05, 0.2)), 0.65),
            (8, breathe("pink", 0.2, 0.74, beats=2.6), 0.8),
            (10, glow("warm", 0.4), 2.5),
        ],
        beat=random.uniform(0.49, 0.54) / speed,
        size=size * random.uniform(0.93, 1.02),
    )
    ducking = duck.play(robot, "pink")
    if hasattr(robot, "say"):
        robot.say("[gasps] Oh!", beside=ducking)
        await duck.at(5.9)
        if ducking.done():
            return
        if side == 1:
            robot.say("[nervous chuckle] Heh... heh.")
        else:
            robot.say("[giggles, flustered] Eep!")
    await ducking
