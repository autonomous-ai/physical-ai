# Learned from: https://mixkit.co/free-stock-video/woman-falls-asleep-in-her-bed-3213/
# 7–15 s, by @rubenvelasco, Mixkit Stock Video Free License. Silent, 8 frames/s.
# Half-second beats. Reach for the bedside light (4), turn it off (4.5), lean out (7),
# roll across to the pillow (10), tuck in (12) and breathe (14–16).
import random

from pai_act.flow import Flow, breathe, fill, glow


async def goodnight(robot, size=1.0, speed=1.0):
    """Turns the light down, rolls onto one cheek and settles with a soft snore and a breath of amber."""
    side = random.choice((-1, 1))
    lamp = {"shoulder": 13, "elbow": 13, "turn": 14 * side, "tilt": 6 * side, "nod": -3}
    # The pillow is at resting height. There is no lift out of sleep.
    night = Flow(
        body=[
            (2, lamp),
            (3, lamp),
            (4.4, {"shoulder": 21, "elbow": 15, "turn": 20 * side, "tilt": 10 * side, "nod": 5}),
            (6.9, {"shoulder": 16, "elbow": 29, "turn": 14 * side, "tilt": 8 * side, "nod": 8}),
            (9.8, {"shoulder": 5, "elbow": 5, "turn": -9 * side, "tilt": -31 * side, "nod": -9}),
            (11.2, {"shoulder": 2, "elbow": 2, "turn": -7 * side, "tilt": -26 * side, "nod": -5}),
            (12.6, {"shoulder": 0, "elbow": 0, "turn": -4 * side, "tilt": -19 * side, "nod": -3}),
            (15, {}),
        ],
        light=[
            (0, glow("warm", 0.92)),
            (3.5, fill("orange", 1.2, level=0.85, back=0.05, down=True), 0.45),
            (4.8, breathe("orange", 0.04, 0.26, 4.8), 1.4),
            (9.9, breathe("warm", 0.035, 0.23, 5.4), 1.8),
        ],
        beat=random.uniform(0.49, 0.50) / speed,
        size=size,
    )
    going = night.play(robot, "warm")
    await night.at(3.4)
    if random.choice((True, False)):
        robot.say("[sleepy, whispering] Night-night.")
    else:
        robot.say("[whispers] Sweet dreams.")
    await night.at(11.6)
    robot.say("[soft snoring] Hrrr... shhh...")
    await going
