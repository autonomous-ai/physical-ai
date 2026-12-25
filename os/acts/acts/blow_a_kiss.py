import random

from pai_act.flow import LEAN, REAR, Flow, breathe, burst, fill, glow, over, twinkle


async def blow_a_kiss(robot, size=1.0, speed=1.0):
    """Pulls back with a pink glow, leans right in to blow a kiss and tips its chin up as the light sparkles."""
    side = random.choice((-1, 1))
    pucker = REAR | {"tilt": 22 * side, "nod": 7, "turn": -9 * side}
    kiss = LEAN | {"tilt": -13 * side, "turn": 5 * side}
    send = Flow(
        body=[
            (2, pucker),
            (2.7, pucker),
            (5.2, kiss),
            (5.8, kiss),
            (7.8, {"shoulder": 6, "elbow": 27, "nod": 17, "turn": -13 * side, "tilt": 15 * side}),
            (9.4, {"tilt": 22 * side, "turn": -11 * side}),
            (12, {}),
        ],
        light=[
            (0, fill("pink", 2.5, back=0.15)),
            (2.7, glow("pink", 0.32), 1.9),
            (5, over(burst("white", 1.4), glow("pink")), 0.15),
            (5.8, over(glow("pink", 0.55), twinkle("pink", high=1, beats=2)), 0.55),
            (9, breathe("warm", 0.4, 0.75), 3),
        ],
        beat=random.uniform(0.47, 0.52) / speed,
        size=min(size, 1.06),
    )
    going = send.play(robot, "pink")
    await send.at(4.6)
    if side > 0:
        robot.say("[playful, blows a kiss] Mwah!")
    else:
        robot.say("[soft kiss] Mmmwah!")
    await going
