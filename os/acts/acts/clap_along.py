import random

from pai_act.flow import Flow, breathe, burst, glow


async def clap_along(robot, size=1.0, speed=1.0):
    """Claps two lights together on two quick dips, holds them apart, then claps once more with a flourish."""
    side = random.choice((-1, 1))
    hits = (2.9, 6.6, 10.5)

    def hands(beat, pixel):
        # Two bright palms close on the same beat as the arm, then fly apart.
        away = min(abs(beat + 0.2 - hit) for hit in hits)
        gap = min(9, 9 * away)
        hand = (1, 0.43, 0.02) if (pixel < 16) == (side > 0) else (0.03, 0.7, 1)
        palm = max(0, min(1, (5 - abs(abs(pixel - 16) - gap)) / 2))
        flash = max(0, 1 - away / 0.45)
        return tuple(c * palm * (1 - flash) + flash for c in hand)

    def open_wide(direction):
        return {"turn": 10 * direction, "tilt": -14 * direction, "shoulder": -8, "elbow": 12, "nod": 6}

    clap = {"turn": 0, "tilt": 0, "shoulder": 7, "elbow": 0, "nod": 0}
    rhythm = Flow(
        body=[
            (1.3, open_wide(side)), (2.7, clap), (4.6, open_wide(-side)), (6.4, clap),
            (7.9, open_wide(side)), (8.7, open_wide(side)),
            (10.3, clap | {"shoulder": 10, "elbow": 0, "nod": -2}),
            (12.3, {"turn": -10 * side, "tilt": 16 * side, "shoulder": 12, "elbow": 26, "nod": 5}),
            (13.7, {"tilt": 3 * side, "shoulder": 5, "elbow": 9, "nod": -8}),
            (15, {}),
        ],
        light=[
            (0, glow("warm", 0.4)), (0.2, hands, 1.1),
            (10.35, burst("white", 2, start=16), 0.18),
            (11.3, breathe("warm", 0.25, 0.85, 3.5), 1.6),
        ],
        beat=random.uniform(0.44, 0.48) / speed, size=size * random.uniform(0.93, 1),
    )
    going = rhythm.play(robot)
    await rhythm.at(hits[0] - 0.1)
    robot.say("[rhythmic, percussive] Pa!")
    await rhythm.at(hits[1] - 0.1)
    robot.say("[rhythmic, percussive] Pak!")
    await rhythm.at(hits[2] - 0.1)
    if side > 0:
        robot.say("[laughing] Ta-da!")
    else:
        robot.say("[delighted] Pah!")
    await going
