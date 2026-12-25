import math
import random

from pai_act.flow import Flow, burst, glow, over, run


async def in_love(robot, size=1.0, speed=1.0):
    """Traces a heart, blushes in double beats and tips its head to give a kiss."""
    side = random.choice((-1, 1))
    point = {"turn": 0, "shoulder": 8, "elbow": -17, "nod": -12, "tilt": 0}

    def cheek(sign):
        return {"turn": sign * 18, "tilt": -sign * 21, "shoulder": 18, "elbow": 4, "nod": 4}

    def crown(sign):
        return {"turn": sign * 13, "tilt": -sign * 12, "shoulder": 19, "elbow": 16, "nod": 14}

    def heartbeat(t, i):
        # A strong beat and a little echo. Two pink arcs meet at the point of the heart.
        phase = t % 3.5
        pulse = sum(strength * math.exp(-10 * (phase - at) ** 2) for at, strength in ((1, 1), (2, 0.7)))
        return (0.38 + 0.62 * pulse, 0.03 + 0.18 * pulse, 0.1 + 0.31 * pulse)

    blush = Flow(
        body=[
            (1.6, point),
            (3.6, cheek(side)),
            (5, crown(side)),
            (6.3, {"turn": 0, "tilt": 0, "nod": 4, "shoulder": 14, "elbow": 6}),
            (7.6, crown(-side)),
            (9, cheek(-side)),
            (11, point),
            (11.8, point),
            (13.6, {"turn": side * 8, "shoulder": 19, "elbow": -4, "tilt": -side * 27, "nod": 15}),
            (14.7, {"shoulder": 16, "tilt": -side * 23, "nod": 10}),
            (17, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.2, over(heartbeat, run("pink", 3.5), run("pink", 3.5, way=-1)), 1.4),
            (11, glow("red", 0.45), 0.8),
            (13.3, burst((1, 0.45, 0.65), 2.8, low=0.3, start=16), 0.35),
            (14.9, glow("warm", 0.4), 2.3),
        ],
        beat=random.uniform(0.415, 0.45) / speed,
        # Limit the forward reach so a larger gesture stays balanced even while looking up or down.
        size=min(size, 1.1) * random.uniform(0.93, 1.0),
    )
    going = blush.play(robot, "pink")
    if random.choice((True, False)):
        await blush.at(5)
        robot.say("[giggles] Hee hee!")
    else:
        await blush.at(5.4)
        robot.say("[shyly] Aww.")
    await blush.at(12.9)
    robot.say("[softly] Mwah!")
    await going
