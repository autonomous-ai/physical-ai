import random

from pai_act.flow import Flow, burst, fill, glow, over, run


async def impatient(robot, size=1.0, speed=1.0):
    """Checks the time, taps faster and faster, then leans right in with an impatient huff."""
    side = random.choice((-1, 1))
    watch = {"turn": 17 * side, "tilt": -16 * side, "nod": -12, "shoulder": 10, "elbow": -7}
    lift = {"turn": 14 * side, "tilt": -10 * side, "nod": -5, "shoulder": 5, "elbow": 3}
    stare = {"turn": 0, "tilt": 7 * side, "nod": 12, "shoulder": 11, "elbow": 2}
    # The ticking hand winds up over amber, then the last tap lights the whole ring.
    waiting = Flow(
        body=[
            (1.8, watch), (2.6, watch),
            (3.6, lift), (4.4, watch), (5.2, lift), (5.9, watch), (6.5, lift), (7.1, watch),
            (8.9, stare), (9.6, stare),
            (11, {"turn": -7 * side, "tilt": 15 * side, "nod": 16, "shoulder": 20, "elbow": -8}),
            (12.9, {"turn": -11 * side, "tilt": 4 * side, "nod": -10, "shoulder": 4, "elbow": -15}),
            (15, {}),
        ],
        light=[
            (0, glow("warm", 0.4)), (0.3, over(fill("orange", 7), run("yellow", 2, width=5)), 1.4),
            (5.1, over(fill("red", 2), run("yellow", 1, width=4)), 1.1),
            (7.3, glow("red", 0.35), 1.5),
            (9.8, burst("orange", 2.3, start=16), 0.4),
            (11.5, fill("orange", 1.8, down=True), 0.8), (13.3, glow("warm", 0.4), 1.7),
        ],
        beat=random.uniform(0.45, 0.48) / speed, size=size * random.uniform(0.93, 1),
    )
    going = waiting.play(robot, "orange")
    await waiting.at(3.3)
    if side > 0:
        robot.say("[impatient] Tsk, tsk.")
    else:
        robot.say("[under breath] Tch, tch.")
    await waiting.at(9.9)
    if side > 0:
        robot.say("[exasperated] Hmph!")
    else:
        robot.say("[frustrated sigh] Haaah.")
    await going
