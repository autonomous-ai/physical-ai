import math
import random

from pai_act.flow import PIXELS, TALL, Flow, breathe, burst, glow, over, twinkle


def clouds(beat, i):
    """Dark violet that rolls round slowly, darker and lighter."""
    k = 0.28 + 0.24 * math.sin(2 * math.pi * (i / PIXELS * 2 - beat / 5))
    return (0.45 * k, 0.05 * k, 1.0 * k)


def rain(beat, i):
    """Drops running down both sides of the ring."""
    down = abs(i - PIXELS / 2) / (PIXELS / 2)  # 1 at the top, 0 at the bottom
    k = max(0.0, 1 - 5 * ((beat * 0.55 + down + (0.37 if i % 2 else 0)) % 1)) * min(1.0, 0.25 + beat / 3)
    return (0.0, 0.25 * k + 0.02, 0.8 * k + 0.05)


async def thunderstorm(robot, size=1.0, speed=1.0):
    """Dark clouds roll in low, a stillness, then lightning: it shoots up in two white flashes, then hides trembling in the rain until it is over."""
    side = random.choice((-1, 1))
    low = {"shoulder": -20, "elbow": -26, "nod": -14}
    high = TALL | {"shoulder": 17, "elbow": 26, "nod": 14}
    storm = Flow(
        body=[
            (2.6, low | {"turn": 16 * side, "tilt": 14 * side}), (5, low | {"turn": -14 * side, "tilt": -12 * side}),
            (6, low | {"turn": 0, "tilt": 0}), (7.2, low),  # still, and dark
            (10, high | {"tilt": 5 * side}), (11.2, high | {"tilt": -5 * side}),
            (13.8, low), (14.4, low | {"sway": 5, "side": 0.6, "throw": 0.4}), (16, low | {"sway": 4}),  # hides, trembling
            (17.8, {"shoulder": -6, "elbow": -8, "nod": 8, "tilt": 14 * side, "sway": 0}), (18.6, {"shoulder": -6, "elbow": -8, "nod": 8, "tilt": 14 * side}),
            (20.4, {}),
        ],
        light=[
            (0, clouds, 1), (5.6, glow("off"), 1),
            (9.3, burst("white", 0.5, low=0.0, start=16), 0.05), (10.1, over(glow("white", 0.25), burst("white", 3, low=0.0, start=16)), 0.05),
            (12.4, over(clouds, rain), 1),
            (18, over(breathe("cyan", 0.1, 0.35, 5), twinkle("white", low=0.0, high=0.6, beats=3, share=0.25)), 2),
        ],
        beat=0.4 / speed,
        size=size,
        follow=0.8,
    )  # fmt: skip
    going = storm.play(robot, "purple")
    await storm.at(1.2)
    robot.say("[low, distant rumble] Rrrrrrrmmmm...")
    await storm.at(10)
    robot.say("[deep, huge, thundering] BOOOOM!")
    await storm.at(17.6)
    robot.say("[tiny, relieved] Phew.")
    await going
