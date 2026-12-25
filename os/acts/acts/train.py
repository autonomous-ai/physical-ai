import math
import random

from pai_act.flow import Flow, burst, glow, over, run


async def train(robot, size=1.0, speed=1.0):
    """Chugs forward in five quickening strokes, a wheel spinning around a white headlight, then toots."""
    side = random.choice((-1, 1))
    # Each stroke goes further down the track. The bright spoke passes the top on every push.
    strokes = (1.6, 4.7, 7.5, 10, 12.25, 14.25)
    pistons = []
    for i, (start, end) in enumerate(zip(strokes, strokes[1:])):
        back = -15 + 3 * i
        pistons.append((start, {"turn": side * 10, "shoulder": back, "elbow": 8, "tilt": -side * 8, "nod": 5}))
        pistons.append(((start + end) / 2, {"shoulder": back + 18, "elbow": -6, "tilt": -side * 2, "nod": -3}))

    def wheel(t, i):
        for a, b in zip(strokes, strokes[1:]):
            if t <= b:
                break
        phase = max(0, (t - a) / (b - a))
        angle = math.tau * (i / 32 - side * (phase - 0.5))
        spoke = (0.5 + 0.5 * math.cos(angle)) ** 6
        lamp = (0.5 + 0.5 * math.cos(math.tau * i / 32)) ** 8
        return (0.04 + lamp + spoke, 0.11 + lamp + 0.72 * spoke, 0.23 + lamp)

    engine = Flow(
        body=[
            *pistons,
            (14.25, {"shoulder": 0, "elbow": 8, "tilt": -side * 8, "nod": 5}),
            (15.6, {"turn": side * 6, "shoulder": 6, "elbow": 26, "nod": 15, "tilt": -side * 15}),
            (18, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.05, wheel, 1.5),
            (15.1, over(burst("white", 2.5), run("cyan", way=side)), 0.35),
            (16, glow("warm", 0.4), 2),
        ],
        beat=random.uniform(0.408, 0.426) / speed,
        size=min(size, 1.25) * random.uniform(0.93, 1.0),
        follow=0.7,
    )
    going = engine.play(robot, "white")
    if random.choice((True, False)):
        await engine.at(2.5)
        robot.say("[rhythmic] Chugga, chugga...")
    else:
        await engine.at(2.75)
        robot.say("[playful] Chuff, chuff...")
    await engine.at(8.1)
    robot.say("[faster] Chugga chugga chugga!")
    await engine.at(14.6)
    robot.say("[excited, high pitch] Choo choo!")
    await going
