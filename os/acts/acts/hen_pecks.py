import random

from pai_act.flow import PECK, Flow, breathe, burst, glow, over


async def hen_pecks(robot, size=1.0, speed=1.0):
    """Struts, cocks its head at a grain on the table, pecks it up in quick stabs, then stands tall and looks round, pleased."""
    side = random.choice((-1, 1))
    corn = (1.0, 0.62, 0.05)
    strut = {"shoulder": 10, "elbow": 18, "nod": 2}
    cocked = {"shoulder": 14, "elbow": -10, "nod": -2, "turn": 8 * side, "tilt": 22 * side}
    ready = {"shoulder": 19, "elbow": -17, "nod": -3, "turn": 8 * side, "tilt": 0}
    down = PECK | {"turn": 8 * side}
    body = [(1.5, strut | {"turn": -9 * side, "tilt": -8 * side}), (3, strut | {"turn": 7 * side, "tilt": 8 * side, "elbow": 10}), (5, cocked), (6.2, cocked), (7.6, ready)]
    beat, pecks = 7.6, []
    for rest in random.choice(((0, 0, 1.2, 0), (0, 1.2, 0, 0), (0, 0, 0))):  # tuk tuk ... tuk
        body += [(beat + 1, down), (beat + 2, ready)]
        pecks.append(beat + 1)
        beat += 2
        if rest:
            body.append((beat + rest, ready | {"nod": 1}))
            beat += rest
    body += [(beat + 2.6, strut | {"turn": -10 * side, "tilt": -18 * side}), (beat + 3.8, strut | {"turn": -10 * side, "tilt": -18 * side}), (beat + 6, {})]
    light = [(0, glow(corn, 0.7))] + [(at - 0.4, over(glow(corn, 0.6), burst("white", 0.8, low=0.0, start=16)), 0.25) for at in pecks]
    hen = Flow(body, [*light, (beat + 1, breathe(corn, 0.6, 1.0, 3), 1)], beat=0.44 / min(speed, 1.25), size=size, follow=0.4)
    going = hen.play(robot, "yellow")
    await hen.at(4.6)
    robot.say(random.choice(("[curious, clucking] Bk-bk-bk?", "[curious, clucking] Buk... buk?")))
    await hen.at(beat + 2.2)
    robot.say("[proud, clucking] Bu-KAWK!")
    await going
