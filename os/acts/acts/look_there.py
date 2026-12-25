import random

from pai_act.flow import Flow, LEAN, breathe, burst, glow, over, run


async def look_there(robot, size=1.0, speed=1.0):
    """Glances aside, checks that you're watching, then stretches out and points with a white spot of light."""
    side = random.choice((-1, 1))
    back = {"turn": -6 * side, "tilt": -13 * side, "shoulder": -7, "elbow": 4, "nod": 9}
    reach = LEAN | {"turn": 21 * side, "tilt": 15 * side}

    def spot(beat, pixel):
        # A quarter turn from the top, in the direction the lamp is pointing.
        distance = abs((pixel + 8 * side + 16) % 32 - 16)
        return (1, 1, 1) if distance <= 5 else (0.46, 0.21, 0.02)

    point = Flow(
        body=[
            (1, {"turn": -4 * side, "tilt": -5 * side, "shoulder": -4, "elbow": -6, "nod": -4}),
            (2.6, {"turn": 19 * side, "tilt": 12 * side, "shoulder": 12, "elbow": 4, "nod": 12}),
            (3.3, {"nod": 6}),
            (5.1, back),
            (6.2, back),
            (7.9, reach),
            (10.3, reach),
            (12.7, {}),
        ],
        light=[
            (0, run("warm", 5, back=0.25, way=-side)),
            (1.9, glow("yellow", 0.65)),
            (3.5, breathe("warm", 0.12, 0.48)),
            (6.3, run("white", 7.2, width=6, way=-side), 0.3),
            (7.8, over(spot, burst("white", 2.5, start=-8 * side)), 0.2),
            (10.4, glow("warm", 0.42), 1.8),
        ],
        beat=random.uniform(0.42, 0.46) / speed,
        size=size * random.uniform(0.94, 1.04),
    )
    going = point.play(robot, "white")
    await point.at(5.2)
    robot.say("[whispers] Psst!")
    await point.at(8.1)
    robot.say("[excited whisper] There!")
    await going
