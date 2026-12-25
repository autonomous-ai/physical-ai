import random

from pai_act.flow import Flow, glow


async def clap_along(robot, size=1.0, speed=1.0):
    """Two quick claps, a pause with the lights wide apart, then another pair and a happy lift."""
    side = random.choice((-1, 1))
    hits = (3.4, 5.8, 10, 12.4)

    def palms(t, pixel):
        # Two equal pools of gold sweep together. White at contact, then straight apart.
        distance = min(abs(t - hit) for hit in hits)
        gap = min(9, distance * 9)
        palm = max(0, min(1, (5 - abs(abs(pixel - 16) - gap)) / 2))
        contact = min(1, max(0, (0.48 - distance) / 0.27))
        return (max(palm, contact), max(0.58 * palm, contact), max(0.04 * palm, contact))

    wide = {"shoulder": -8, "elbow": 9, "nod": 6, "tilt": 5 * side, "turn": -3 * side}
    together = {"shoulder": 9, "elbow": -3, "nod": -3, "tilt": 0, "turn": 0}
    rhythm = Flow(
        body=[
            (2, wide), (3.2, together), (4.4, wide), (5.6, together),
            (7.2, wide), (8.6, wide),
            (9.8, together), (11, wide), (12.2, together),
            (14.4, {"shoulder": 15, "elbow": 25, "nod": 8, "tilt": -9 * side, "turn": 7 * side}),
            (17, {}),
        ],
        light=[(0, palms), (12.8, glow("yellow", 0.9), 1), (14.6, glow("warm", 0.4), 2.4)],
        beat=random.uniform(0.4, 0.435) / speed, size=size * random.uniform(0.95, 1),
    )
    going = rhythm.play(robot)
    await rhythm.at(hits[0])
    robot.say("[rhythmic, playful] Clap!")
    await rhythm.at(hits[1])
    robot.say("[bright, rhythmic] Clap!")
    await rhythm.at(hits[2])
    if side > 0:
        robot.say("[delighted, rhythmic] Clap, clap!")
    else:
        robot.say("[laughing, rhythmic] Clap, clap!")
    await going
