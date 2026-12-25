# Learned from: https://commons.wikimedia.org/wiki/File:Muscle_Strengthening_at_Home_-_Overhead_Press.webm, seconds 18.25 to 25.25, by CDC, public domain.
# At 8 fps the wrists lift on frame 7, stay overhead on 20-32 and lower on 33-41. The shoulders stay put.
import random

from pai_act.flow import CHIN_UP, Flow, burst, fill, glow, over, run


async def copy_me(robot, size=1.0, speed=1.0):
    """Shows a stretch up and down, then counts out a turn in light and wiggles in delight."""
    side = random.choice((-1, 1))
    ready = {"shoulder": -6, "elbow": -14, "nod": 4, "tilt": 13 * side}
    high = CHIN_UP | {"tilt": 0}
    low = {"shoulder": -10, "elbow": -14, "nod": 0, "tilt": -16 * side}
    show = Flow(
        body=[
            (1.1, ready),
            (1.7, ready),
            (4.8, high),
            (7.9, high),
            (10.4, low),
            (11.4, low),
            (12.5, {"elbow": -4, "tilt": 0, "sway": 10 * side, "throw": 0.25}),
            (13.7, {}),
        ],
        light=[
            (0, glow("cyan", 0.32)),
            (1.7, fill("cyan", 3, level=1, back=0.3), 0.2),
            (5, run("warm", 3, width=15, back=0.48, way=side), 0.5),
            (8, fill("cyan", 2.5, level=1, back=0.16, down=True), 0.3),
            (10.6, run("warm", 1.4, way=-side), 0.3),
            (12, over(burst("white", 1.4), glow("yellow", 0.6)), 0.2),
            (13, glow("warm", 0.45), 0.8),
        ],
        beat=max(0.43, 0.5 / speed),
        size=min(size, 1.04),
    )
    going = show.play(robot, "cyan")
    await show.at(1.7)
    robot.say("[playful, encouraging] Up!")
    await show.at(8)
    robot.say("[playful] Down!")
    await show.at(12)
    robot.say("[delighted] Yay!")
    await going
