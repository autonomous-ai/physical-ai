import random

from pai_act.flow import COIL, TALL, Flow, breathe, fill


async def giraffe(robot, size=1.0, speed=1.0):
    """Unfolds a long golden neck to its full height and chews in two slow sideways circles up there."""
    side = random.choice((-1, 1))
    low = COIL | {"turn": -14 * side, "tilt": 9 * side, "nod": -11}
    tall = TALL | {"turn": 11 * side, "tilt": -6 * side, "nod": 12}
    # Hold the neck high. The chin travels down on one side and up on the other.
    chew = [
        (0.8, {"turn": 18 * side, "tilt": -11 * side, "nod": 2}),
        (1.6, {"turn": 9 * side, "tilt": -3 * side, "nod": -11}),
        (2.4, {"turn": -2 * side, "tilt": 6 * side, "nod": 0}),
        (3.2, tall),
    ]
    gold = fill((1, 0.64, 0.04), 3.6, level=1, back=0.45)

    def coat(beat, i):
        return (0.21, 0.07, 0.01) if i % 8 < 3 else gold(beat, i)

    neck = Flow(
        body=[
            (1.9, low),
            (2.5, low),
            (6.1, tall),
            (6.7, tall),
            *((start + beat, pose) for start in (6.7, 9.9) for beat, pose in chew),
            (15.6, {}),
        ],
        light=[
            (0, breathe("warm", 0.32, 0.68)),
            (2.5, coat, 0.7),
            (13.1, breathe("warm", 0.32, 0.72), 2.5),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=size,
    )
    going = neck.play(robot, "yellow")
    await neck.at(6.1)
    robot.say("[curious, high] Oooh!")
    await neck.at(8.3)
    robot.say("[chewing, soft] Chomp.")
    await neck.at(11.5)
    robot.say("[chewing, contented] Mmmunch.")
    await going
