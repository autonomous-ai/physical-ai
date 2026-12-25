import math
import random

from pai_act.flow import PIXELS, TALL, Flow, breathe, burst, glow, over, twinkle


def clouds(beat, i):
    """Dark violet that rolls round slowly, darker and lighter."""
    k = 0.10 + 0.10 * math.sin(2 * math.pi * (i / PIXELS * 2 - beat / 5))
    return (0.45 * k, 0.05 * k, 1.0 * k)


def rain(beat, i):
    """Drops running down both sides of the ring."""
    down = abs(i - PIXELS / 2) / (PIXELS / 2)  # 1 at the top, 0 at the bottom
    k = max(0.0, 1 - 5 * ((beat * 0.55 + down + (0.37 if i % 2 else 0)) % 1)) * min(1.0, 0.25 + beat / 3)
    return (0.0, 0.25 * k + 0.02, 0.8 * k + 0.05)


async def thunderstorm(robot, size=1.0, speed=1.0):
    """Dark clouds roll in low, a stillness, then lightning: it shoots up white, cowers from the thunder, and the rain comes softly down."""
    side = random.choice((-1, 1))
    low = {"shoulder": -14, "elbow": -17, "nod": -6}
    peek = random.choice((8, 12)) * side
    storm = Flow(
        body=[
            (2.6, low | {"turn": 14 * side, "tilt": 12 * side}), (4.6, low | {"turn": -10 * side, "tilt": -10 * side}),
            (5.8, low | {"turn": 0, "tilt": 0}), (6.8, low),  # still
            (9.4, TALL | {"shoulder": 18, "elbow": 26, "nod": 14}), (10.2, TALL | {"shoulder": 18, "elbow": 26, "nod": 14}),
            (12.7, low | {"nod": -15}), (13.6, low | {"nod": -15}),  # hides
            (15.2, {"shoulder": -4, "elbow": -6, "nod": 6, "tilt": peek}), (16.4, {"shoulder": -4, "elbow": -6, "nod": 6, "tilt": peek}),
            (18.5, {}),
        ],
        light=[
            (0, clouds, 1.5), (6, glow("off"), 0.6),
            (8.2, burst("white", 3, low=0.0), 0.1),
            (11.4, over(clouds, rain), 1),
            (15.4, over(breathe("cyan", 0.08, 0.3, 5), twinkle("white", low=0.0, high=0.5, beats=3, share=0.25)), 2),
        ],
        beat=0.42 / speed,
        size=size,
        follow=0.8,
    )  # fmt: skip
    going = storm.play(robot, "purple")
    await storm.at(1.2)
    robot.say("[low, distant rumble] Rrrrrrrmmmm...")
    await storm.at(8.6)
    robot.say("[deep, huge, thundering] BOOOOM!")
    await storm.at(14.6)
    robot.say("[tiny, relieved] Phew.")
    await going
