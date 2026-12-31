# Half-second beats. Doubled over twice, a gasp for air between, and giggles left at the end. Read as laughing 7 of 8 on the real lamp, with the shoulder 4 higher at the gasps.
import random

from pai_act.flow import Flow, glow

VOICE = "laughs"


async def laugh(robot, size=1.0, speed=1.0):
    """Doubles over laughing, comes up for air, doubles over again, and giggles itself out: that's funny!"""
    side = random.choice((-1, 1))
    roll = random.uniform(11, 12) * side / max(1, size) ** 1.5
    hid = {"turn": 0, "tilt": 0, "shoulder": 2, "elbow": -23, "nod": -17}
    boo = {"turn": 0, "shoulder": 2, "elbow": 11, "nod": 14}
    peep = hid | {"elbow": -19, "nod": 2, "tilt": -0.7 * roll}
    await Flow(
        body=[
            (1.6, hid), (2.5, hid),
            (4.1, boo | {"tilt": roll}), (5.1, boo | {"tilt": roll}),
            (6.8, hid), (7.7, hid), (8.6, peep), (9.3, peep), (10.1, hid), (10.7, hid),
            (12.3, boo | {"tilt": -roll}),
            *((13.6 + 1.1 * n, boo | {"tilt": 0.6 * roll * (-1) ** n, "nod": 7 + 6 * (n % 2)}) for n in range(4)),
            (18.8, {}),
        ],
        # Shakes with it, brightest as it doubles over; full on you with each gasp, then giggles out.
        light=[
            (0, glow("warm", 0.32)),
            (0.1, glow("yellow", 0.9), 1.3), (1.6, glow("orange", 0.45), 0.5), (2.2, glow("yellow", 0.8), 0.5),
            (2.8, glow("yellow", 1), 1.2), (5.1, glow("orange", 0.5), 1.4), (6.8, glow("yellow", 0.85), 0.5),
            (7.5, glow("orange", 0.45), 0.6), (8.4, glow("yellow", 0.8), 0.6), (9.3, glow("orange", 0.5), 0.8),
            (10.7, glow("yellow", 1), 1.2),
            *((13.2 + 1.1 * n, glow("yellow" if n % 2 else "orange", 0.95 - 0.15 * n), 0.6) for n in range(4)),
            (17, glow("warm", 0.32), 1.8),
        ],
        beat=random.uniform(0.47, 0.5) / speed,
        size=size / max(1, speed) ** 0.7,  # a quick one is smaller, or the motors slow it
        follow=0.1,
    ).play(robot, "yellow", face="smile")
