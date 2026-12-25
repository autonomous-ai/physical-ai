import random

from pai_act.flow import Flow, breathe, burst, fill, glow, over, run


async def frog(robot, size=1.0, speed=1.0):
    """Squats and croaks, then springs across the pond twice with a green splash on each landing."""
    side = random.choice((-1, 1))
    low = {"turn": -7 * side, "tilt": 8 * side, "shoulder": -17, "elbow": -23, "nod": 15}
    land = {"turn": 16 * side, "tilt": -11 * side, "shoulder": -15, "elbow": -22, "nod": 14}
    pond = breathe("green", 0.25, 0.75, beats=4)
    spring = over(fill("green", 1.3), burst("yellow", 2, start=16))
    hops = Flow(
        body=[
            (1.6, low),
            (2.5, low),
            (4.4, {"turn": 8 * side, "tilt": -8 * side, "shoulder": 10, "elbow": 11, "nod": 6}),
            (6.3, land),
            (7.3, land),
            (9.6, {"turn": -6 * side, "tilt": 5 * side, "shoulder": 14, "elbow": 18, "nod": 9}),
            (11.9, low | {"turn": -16 * side, "tilt": 12 * side}),
            (12.8, {"turn": -12 * side, "nod": 10}),
            (14.8, {}),
        ],
        light=[
            (0, pond),
            (2.8, spring, 0.45),
            (5.7, over(pond, run("cyan", 1.6, width=15, way=side)), 0.45),
            (7.8, spring, 0.45),
            (11.2, over(pond, run("cyan", 1.8, width=15, way=-side)), 0.5),
            (13, glow("warm", 0.32), 1.7),
        ],
        beat=random.uniform(0.47, 0.5) / speed,
        size=size * random.uniform(0.93, 1.04),
    )
    going = hops.play(robot, "green")
    if random.choice((True, False)):
        await hops.at(1.8)
        if going.done():
            return
        robot.say("[low, throaty] Brrrup!")
    await hops.at(7)
    if going.done():
        return
    robot.say("[playful, rising] Ribbit!")
    await going
