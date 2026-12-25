import random

from pai_act.flow import Flow, breathe, burst, glow, over, run, twinkle


async def thunderstorm(robot, size=1.0, speed=1.0):
    """Clouds roll in, lightning strikes and the whole lamp shivers before the rain dies away."""
    side = random.choice((-1, 1))
    hush = {"turn": -12 * side, "tilt": 9 * side, "shoulder": 7, "elbow": 12, "nod": 15}
    storm = Flow(
        body=[
            (2.3, {"turn": 14 * side, "tilt": -15 * side, "elbow": 8, "nod": 13}),
            (3.7, {"shoulder": -5, "elbow": -7, "nod": 2, "turn": 8 * side}),
            (5.9, hush),
            (6.6, hush),
            (8.6, {"turn": 2 * side, "tilt": -7 * side, "shoulder": -17, "elbow": -22, "nod": -11,
                   "sway": 6, "throw": 0.8, "dip": 3}),
            (11, {"shoulder": -8, "elbow": -11, "tilt": 0, "nod": 7, "sway": 4, "dip": 1}),
            (12.7, {"sway": 0, "dip": 0, "turn": 0, "elbow": 5, "nod": 4}),
            (15, {}),
        ],
        light=[
            (0, over(breathe("purple"), run("blue", 3.5, way=side))),
            (2.4, burst("cyan", 1.4), 0.2), (3.3, run("blue", 2.6, back=0.18)),
            (6.5, burst("white", 1.3), 0.12), (7.7, burst("white", 2, start=16), 0.1),
            (8.7, over(twinkle("cyan", beats=2), breathe("blue"))), (12.4, glow("off"), 2.6),
        ],
        beat=random.uniform(0.46, 0.49) / speed, size=size * random.uniform(0.92, 1.03),
    )
    move = storm.play(robot, "blue")
    await storm.at(2.8)
    robot.say("[low, rumbling] Rrrrr...")
    await storm.at(6.9)
    robot.say(random.choice(("[startled] Krrr-boom!", "[gasps] Ka-BOOM!")))
    await move
