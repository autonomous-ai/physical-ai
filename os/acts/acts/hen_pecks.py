import random

from pai_act.flow import Flow, breathe, burst, glow


async def hen_pecks(robot, size=1.0, speed=1.0):
    """Struts, cocks its head at something on the table, and pecks it up: one, two, three, then looks round, pleased."""
    side = random.choice((-1, 1))
    up = {"shoulder": 6, "elbow": 22, "nod": 12}
    cocked = {"shoulder": -16, "elbow": -2, "nod": 6, "turn": 9 * side, "tilt": 20 * side}
    down = {"shoulder": -21, "elbow": -13, "nod": -17, "tilt": 5 * side}
    body = [(1.6, up | {"turn": -8 * side}), (3, up | {"turn": 6 * side, "elbow": 14}), (4.6, cocked), (5.4, cocked)]
    beat, pecks = 5.4, []
    for wait in random.choice(((1, 1, 1), (1, 1.6, 1), (1, 1, 1.6))):
        pecks.append(beat + 1.1)
        body += [(beat + 1.1, down), (beat + 1.1 + wait, {"shoulder": -16, "elbow": -2, "nod": 7, "tilt": 5 * side})]
        beat += 1.1 + wait
    body += [(beat + 2, up | {"turn": -10 * side, "tilt": -16 * side}), (beat + 3, up | {"turn": -10 * side, "tilt": -16 * side}), (beat + 5.4, {})]
    light = [(0, glow("yellow", 0.6)), (4, glow("orange", 0.7), 1)]
    light += [(at - 0.1, burst("red", 1.0, low=0.35, start=16), 0.2) for at in pecks]
    hen = Flow(body, [*light, (beat + 1, breathe("yellow", 0.5, 1.0, 3), 1)], beat=0.42 / speed, size=size, follow=0.6)
    going = hen.play(robot, "yellow")
    await hen.at(4.4)
    robot.say(random.choice(("[curious, clucking] Bk-bk-bk?", "[curious, clucking] Buk... buk?")))
    await hen.at(beat + 1.8)
    robot.say("[proud, clucking] Bu-KAWK!")
    await going
