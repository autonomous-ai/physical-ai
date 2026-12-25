import random

from pai_act.flow import COIL, Flow, breathe, fill, glow, over, twinkle


async def freezing(robot, size=1.0, speed=1.0):
    """Huddles low in icy blue, shivers from side to side and lifts its face into a warm glow."""
    side = random.choice((-1, 1))
    huddle = COIL | {"nod": -12, "tilt": 13 * side}
    chatter = {"shoulder": -17, "elbow": -15, "nod": -6, "tilt": 0, "sway": 4 * side,
               "side": 0.8, "throw": 0.25, "dip": 6}
    chill = Flow(
        body=[
            (1.3, {"shoulder": 6, "elbow": 14, "nod": 11}),
            (3.9, huddle),
            (4.6, huddle),
            (6, chatter | {"turn": -12 * side, "tilt": 8 * side}),
            (7.8, chatter | {"turn": 12 * side, "tilt": -8 * side, "elbow": -5}),
            (9.5, chatter | {"turn": -10 * side, "tilt": 11 * side}),
            (11.2, huddle | {"turn": 0, "sway": 0, "dip": 0}),
            (13, {"shoulder": -12, "elbow": -7, "nod": 14, "tilt": 0}),
            (15, {}),
        ],
        light=[
            (0, glow("warm", 0.55)),
            (0.6, fill("blue", 2.7, level=1, back=0.1), 0.6),
            (4.6, over(glow("blue", 0.85), twinkle("cyan", beats=1.5, share=0.6)), 0.4),
            (9.7, glow("blue", 0.46), 1),
            (11.5, breathe("warm", 0.5, 1), 2.4),
        ],
        beat=max(0.42, random.uniform(0.46, 0.5) / speed),
        size=min(size, 1.05),
    )
    going = chill.play(robot, "blue")
    await chill.at(4.8)
    robot.say("[shivering, teeth chattering] B-b-b-brrrrrr!")
    await chill.at(12)
    robot.say("[relieved, soft] Ahhh.")
    await going
