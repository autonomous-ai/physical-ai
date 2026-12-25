import random

from pai_act.flow import Flow, breathe, burst, glow, halves, over, run


async def look_there(robot, size=1.0, speed=1.0):
    """Glances aside, looks back to catch your eye, then points with its chin and one bright side of the ring."""
    side = random.choice((-1, 1))
    # The lamp's right is the viewer's left.
    tip = glow("yellow")
    shade = glow("orange", 0.1)
    arrow = halves(tip, shade) if side > 0 else halves(shade, tip)
    back = {"turn": -6 * side, "tilt": -13 * side, "shoulder": -7, "elbow": 4, "nod": 9}
    point = Flow(
        body=[
            (1, {"turn": -4 * side, "tilt": -5 * side, "shoulder": -4, "elbow": -6, "nod": -4}),
            (2.6, {"turn": 19 * side, "tilt": 12 * side, "shoulder": 12, "elbow": 4, "nod": 12}),
            (3.3, {"nod": 6}),
            (5.1, back),
            (6.2, back),
            (8, {"turn": 21 * side, "tilt": 17 * side, "shoulder": 20, "elbow": 5, "nod": 16}),
            (9.1, {"shoulder": 17, "elbow": -4, "nod": -5}),
            (10.2, {"tilt": 12 * side, "elbow": 3, "nod": 11}),
            (11.2, {"nod": 10}),
            (13.3, {}),
        ],
        light=[
            (0, run("warm", 5, back=0.2, way=-side)),
            (1.7, arrow, 0.7),
            (3.5, breathe("warm", 0.18, 0.6)),
            (6.2, run("orange", 6, width=13, way=-side), 0.4),
            (7.8, over(arrow, burst("white", 1.4, start=-8 * side)), 0.3),
            (9.4, arrow),
            (11, breathe("warm", 0.25, 0.45), 2),
        ],
        beat=random.uniform(0.42, 0.46) / speed,
        size=size * random.uniform(0.93, 1.04),
    )
    going = point.play(robot, "yellow")
    if random.choice((True, False)):
        await point.at(5.2)
        if going.done():
            return
        robot.say("[whispers] Psst!")
    await point.at(8)
    if going.done():
        return
    robot.say("[excited whisper] There!")
    await going
