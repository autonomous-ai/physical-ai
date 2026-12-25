import math
import random

from pai_act.flow import Flow, breathe, burst, over, twinkle


def horizon(beat, pixel):
    # A thin red edge climbs both sides of the ring before the first gold shows.
    height = (1 + math.cos(math.tau * pixel / 32)) / 2
    day = min(1, max(0, (beat - 3 * height) / 4))
    return (0.05 + 0.95 * (1 - (1 - day) ** 3), 0.02 + 0.78 * day ** 2, 0.6 * (1 - day) ** 4)


async def sunrise(robot, size=1.0, speed=1.0):
    """Sinks into blue twilight, then traces a rising arc as a hum swells and the ring fills with gold."""
    east = random.choice((-1, 1))
    night = {"shoulder": -27, "elbow": -30, "turn": 18 * east, "tilt": 11 * east, "nod": -12}
    dawn = Flow(
        body=[
            (2.8, night),
            (3.8, night),
            (6, {"shoulder": -15, "elbow": -16, "nod": -3, "turn": 13 * east, "tilt": 4 * east}),
            (9, {"shoulder": 13, "elbow": 21, "nod": 2, "turn": -4 * east, "tilt": -6 * east}),
            (11, {"shoulder": 18, "elbow": 30, "nod": 9, "turn": -13 * east, "tilt": -10 * east}),
            (12.2, {"shoulder": 16, "elbow": 28, "nod": 6, "turn": -14 * east}),
            (15.6, {}),
        ],
        light=[
            (0, over(breathe("blue", 0.18, 0.54), twinkle("purple", high=0.42))),
            (3.4, horizon, 1.6),
            (10.2, over(burst("white", 3, start=16), breathe("yellow", 0.72, 1)), 0.7),
            (12.3, breathe("warm", 0.4, 0.98, 6), 3.2),
        ],
        beat=random.uniform(0.46, 0.49) / speed,
        size=size,
    )
    going = dawn.play(robot, "warm")
    await dawn.at(5.3)
    if random.choice((True, False)):
        robot.say("[softly humming, rising] Mmmmmm...")
    else:
        robot.say("[soft, rising] Ooooh...")
    await dawn.at(10.4)
    robot.say("[awed, breathy] Ahh.")
    await going
