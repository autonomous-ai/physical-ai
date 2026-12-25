import random

from pai_act.flow import Flow, breathe, burst, glow, over, run


async def boat_at_sea(robot, size=1.0, speed=1.0):
    """Rides a swell, rolls over a crest of blue and white foam, then rocks gently to rest."""
    side = random.choice((-1, 1))
    swell = {"turn": 9 * side, "tilt": -16 * side, "shoulder": -5, "elbow": 12, "nod": 6}
    trough = {"turn": 0, "tilt": 0, "shoulder": 8, "elbow": -12, "nod": -9}
    foam = run("cyan", beats=4, width=11, way=side)
    sea = Flow(
        body=[
            (2, swell), (4, trough),
            (6.5, {"turn": -14 * side, "tilt": 24 * side, "shoulder": -12, "elbow": 23, "nod": 14}),
            (7.3, {"tilt": 21 * side, "nod": 11}),
            (9.8, trough), (12, swell),
            (14, {"turn": -5 * side, "tilt": 8 * side, "shoulder": 4, "elbow": -6, "nod": -4}),
            (16, {}),
        ],
        light=[
            (0, breathe("blue", 0.25, 1, 4)),
            (2, over(glow("blue", 0.7), foam), 2),
            (6.4, over(burst("white", 2, start=8 * side), glow("blue", 0.85)), 0.4),
            (8, over(breathe("blue", 0.35, 1, 4), run("cyan", 5, way=-side)), 1.2),
            (13, glow("warm", 0.35), 3),
        ],
        beat=random.uniform(0.45, 0.48) / speed, size=size * random.uniform(0.92, 1.05),
    )
    move = sea.play(robot, "blue")
    await sea.at(0.7)
    robot.say(random.choice(("[playful] Ahoy!", "[cheerful] All aboard!")))
    await sea.at(5.4)
    robot.say("[laughs] Whoa!")
    await move
