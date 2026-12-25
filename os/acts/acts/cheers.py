import random

from pai_act.flow import Flow, burst, fill, glow, over, twinkle


async def cheers(robot, size=1.0, speed=1.0):
    """Raises a golden light, reaches out to clink glasses, then tips its head back for a sip."""
    side = random.choice((-1, 1))
    raised = {"turn": 14 * side, "tilt": 7 * side, "shoulder": 1, "elbow": 23, "nod": 6}
    bubbles = twinkle("white", low=0, high=0.8, beats=2, share=0.15)
    toast = Flow(
        body=[
            (1, {"elbow": -7, "nod": -5}),
            (3.5, raised), (4.5, raised),
            (6.5, {"turn": 0, "tilt": -14 * side, "shoulder": 16, "elbow": 6, "nod": 9}),
            (7.5, {"tilt": -5 * side, "shoulder": 6, "elbow": 10}),
            (10, {"turn": -8 * side, "tilt": 11 * side, "shoulder": -16, "elbow": 12, "nod": 16}),
            (11, {"tilt": 7 * side, "nod": 13}), (13.5, {}),
        ],
        light=[
            (0, fill("yellow", 3.4, back=0.15)),
            (2.8, over(bubbles, glow("yellow", 0.75)), 1),
            (6.2, over(burst("white", 1.5, start=8 * side), glow("yellow", 0.65)), 0.2),
            (8, fill("yellow", 3, down=True, back=0.18), 0.6),
            (11, glow("warm", 0.35), 2.5),
        ],
        beat=random.uniform(0.46, 0.5) / speed, size=size * random.uniform(0.92, 1.04),
    )
    move = toast.play(robot, "yellow")
    await toast.at(1.4)
    robot.say(random.choice(("[warmly] To us!", "[excited] Glasses up!")))
    await toast.at(5.6)
    robot.say("[laughing] Cheers!")
    await move
