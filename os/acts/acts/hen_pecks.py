import random

from pai_act.flow import PECK, TALL, Flow, breathe, burst, glow, over


def comb(beat, i):
    """A red comb over a yellow face."""
    return (1.0, 0.02, 0.0) if i <= 3 or i >= 29 else (0.9, 0.52, 0.03)


async def hen_pecks(robot, size=1.0, speed=1.0):
    """Struts, cocks its head at a grain on the table, pecks it up in quick stabs, then stands tall and looks round, pleased."""
    side = random.choice((-1, 1))
    corn = (1.0, 0.62, 0.05)
    strut = {"shoulder": 10, "elbow": 18, "nod": 2}
    cocked = {"shoulder": 14, "elbow": -10, "nod": -2, "turn": 8 * side, "tilt": 22 * side}
    ready = {"shoulder": 19, "elbow": -17, "nod": -3, "turn": 8 * side, "tilt": 0}
    down = PECK | {"shoulder": 19, "turn": 8 * side}
    body = [(1.6, strut | {"turn": -9 * side, "tilt": -8 * side}), (3.6, cocked), (4.4, cocked), (5.4, ready)]
    beat, pecks = 5.4, []
    for rest in random.choice(((0, 0.9, 0), (0.9, 0, 0), (0, 0))):  # tuk tuk ... tuk
        body += [(beat + 1, down), (beat + 2, ready)]
        pecks.append(beat + 1)
        beat += 2
        if rest:
            body.append((beat + rest, ready | {"nod": 1}))
            beat += rest
    crow = beat + 2.9
    body += [(crow, TALL | {"nod": 14, "turn": -8 * side, "tilt": 0}), (crow + 1.2, TALL | {"nod": 14, "turn": -8 * side, "tilt": 0})]
    body.append((crow + 3.6, {}))
    light = [(0, glow(corn, 0.45))]
    for at in pecks:  # a tap of light on the table with each
        light += [(at - 0.45, over(glow(corn, 0.3), burst("white", 0.7, low=0.0, start=16)), 0.15)]
    hen = Flow(body, [*light, (crow - 1, comb, 0.7), (crow + 1.6, breathe(corn, 0.35, 0.6, 5), 1.5)], beat=0.44 / min(speed, 1.25), size=size, follow=0.4)
    going = hen.play(robot, "yellow")
    await hen.at(2.9)
    robot.say(random.choice(("[curious, clucking] Bk-bk-bk?", "[curious, clucking] Buk... buk?")))
    await hen.at(crow - 0.6)
    robot.say("[proud, loud, crowing hen] Bu-KAWWWK!")
    await going
