import random

from pai_act.flow import CURL, Flow, breathe, burst, over


async def sorry(robot, size=1.0, speed=1.0):
    """Recoils at a mistake, bows very low in blue, then peeks up sideways to see if all is forgiven."""
    side = random.choice((-1, 1))
    startle = {"turn": 13 * side, "tilt": -14 * side, "shoulder": -12, "elbow": 10, "nod": 14}
    bow = CURL | {"turn": 0, "tilt": 0, "shoulder": 11}
    peek = {"turn": -12 * side, "tilt": 18 * side, "shoulder": 1, "elbow": -14, "nod": 16}

    def tear(beat, i):
        # One bright drop rolls down the cheek and hangs for a beat at the chin.
        position = min(16, 4 + beat * 4)
        strength = max(0, 1 - abs((i * side) % 32 - position) / 3)
        return 0.62 * strength, 0.88 * strength, strength

    apology = Flow(
        body=[
            (1.2, startle),
            (1.9, startle),
            (3.4, {"turn": 18 * side, "tilt": 0, "shoulder": -15, "elbow": -9, "nod": -8}),
            (5.8, bow),
            (7.3, bow),
            (9.4, peek),
            (10.2, peek),
            (11.7, {"turn": -4 * side, "tilt": 7 * side, "elbow": -22, "nod": -6}),
            (14.3, {}),
        ],
        light=[
            (0, breathe("warm", 0.37, 0.78)),
            (0.9, burst("white", 1.4, low=0.3), 0.3),
            (1.6, breathe("blue", 0.5, 0.95), 1.3),
            (3.2, over(breathe("blue", 0.48, 0.93, 5.2), tear), 0.5),
            (7.7, breathe((0.1, 0.56, 1), 0.48, 0.88), 1.5),
            (11, breathe("warm", 0.32, 0.68), 3.4),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=size,
    )
    going = apology.play(robot, "blue")
    await apology.at(1.2)
    robot.say("[startled, small] Oops!")
    await apology.at(5.8)
    robot.say("[apologetic, hushed] Sorry.")
    await apology.at(9.5)
    robot.say("[tentative, soft] Hmm?")
    await going
