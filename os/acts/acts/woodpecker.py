import random

from pai_act.flow import Flow, breathe, burst, glow, over, run


async def woodpecker(robot, size=1.0, speed=1.0):
    """Listens with one ear cocked, taps three times on wood, listens again and taps faster higher up."""
    side = random.choice((-1, 1))
    ear = {"turn": side * 12, "shoulder": -9, "elbow": -11, "tilt": -side * 23, "nod": 10}
    ready = {"turn": side * 16, "shoulder": -3, "elbow": -12, "tilt": -side * 4, "nod": 12}
    peck = dict(ready, shoulder=4, elbow=-14, nod=5, tilt=0)
    high = dict(ready, shoulder=9, elbow=8, nod=9)
    knock = dict(peck, shoulder=15, elbow=6, nod=2)
    bark = (0.54, 0.17, 0.025)
    listening = over(breathe(bark, 0.3, 0.85, 3), run("warm", 3, width=6, way=side))
    # A fleck of gold at the beak on contact, then back to the wood between taps.
    hits = (3.5, 4.6, 5.7, 10.8, 11.8, 12.8)
    bird = Flow(
        body=[
            (1.6, ear),
            (2.5, ready),
            (2.95, ready),
            (3.5, peck),
            (4.05, ready),
            (4.6, peck),
            (5.15, ready),
            (5.7, peck),
            (6.4, ready),
            (8.2, dict(ear, tilt=side * 18, shoulder=3, elbow=5)),
            (9.7, high),
            (10.3, high),
            (10.8, knock),
            (11.3, high),
            (11.8, knock),
            (12.3, high),
            (12.8, knock),
            (13.6, dict(high, tilt=-side * 15)),
            (15.5, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.1, listening),
            *((t - 0.12, burst("yellow", 0.65, low=0.13, start=16), 0.18) for t in hits[:3]),
            (6.4, listening, 0.7),
            *((t - 0.12, burst("yellow", 0.65, low=0.13, start=16), 0.18) for t in hits[3:]),
            (13.6, glow("warm", 0.4), 1.9),
        ],
        # Leave at least a third of a second between sparks.
        beat=random.uniform(0.425, 0.45) / min(speed, 1.24),
        size=min(size, 1.3) * random.uniform(0.93, 1.0),
        follow=0.45,
    )
    going = bird.play(robot, "warm")
    if random.choice((True, False)):
        await bird.at(3.2)
        robot.say("[playful, staccato] Tok, tok, tok!")
    else:
        await bird.at(3.3)
        robot.say("[curious, quick] Tuk tuk tuk?")
    await bird.at(10.55)
    robot.say("[quick, excited] Tock-tock-tock!")
    await going
