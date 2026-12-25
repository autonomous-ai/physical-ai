# Learned from: https://commons.wikimedia.org/wiki/File:Dog_wagging_tail.webm, seconds 0 to 3.5, by Liannadavis, CC BY-SA 4.0.
# At 8 fps the tail dips at frames 0, 3, 6, 10, 14 and 21. The nose stays within 7% of the picture's height.
import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, run


async def dog_waits(robot, size=1.0, speed=1.0):
    """Keeps its eyes on you like a dog waiting for a treat, wagging fast, pausing and perking up."""
    side = random.choice((-1, 1))
    # Each beat is four pictures. The base wags in place of the tail, the face counters it.
    wag = {"shoulder": -13, "elbow": -11, "nod": 14, "sway": 7 * side, "throw": 0, "side": 0.43}
    wait = Flow(
        body=[
            (0.8, wag),
            (1.6, {"nod": 6}),
            (2.5, {"nod": 16}),
            (3.5, {"nod": 6, "side": 0.6}),
            (4.3, {"nod": 15, "tilt": 17 * side, "sway": 0}),
            (4.8, {"tilt": 17 * side}),
            (5.3, {"nod": 7, "sway": 6 * side}),
            (6, {"nod": 17, "elbow": 4, "tilt": 3 * side, "sway": 0}),
            (6.8, {}),
        ],
        light=[
            (0, over(glow("orange", 0.52), run("yellow", 0.86, way=side))),
            (3.5, breathe("warm", 0.32, 0.56), 0.7),
            (5.3, fill("yellow", 0.7, back=0.26), 0.15),
            (6, burst("white", 1.2, low=0.42), 0.18),
        ],
        beat=0.5 / speed,
        size=min(size, 1.04),
        follow=0.65,
    )
    going = wait.play(robot)
    await wait.at(0.8)
    robot.say("[eager puppy, panting] Heh heh heh!")
    await wait.at(5.9)
    robot.say("[little puppy bark] Ruff!")
    await going
