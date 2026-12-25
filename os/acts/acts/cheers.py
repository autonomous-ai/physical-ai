import random

from pai_act.flow import Flow, burst, fill, glow, over, twinkle


async def cheers(robot, size=1.0, speed=1.0):
    """Raises a golden light, reaches out to clink glasses, then tips its head back for a sip."""
    side = random.choice((-1, 1))
    raised = {"turn": 14 * side, "tilt": 7 * side, "shoulder": 4, "elbow": 23, "nod": 6}
    bubbles = twinkle("white", low=0, high=0.8, beats=2, share=0.15)
    toast = Flow(
        body=[
            (1, {"turn": 5 * side, "elbow": 5, "nod": 3}),
            (3.5, raised), (4.5, raised),
            (6.4, {"turn": 0, "tilt": -15 * side, "shoulder": 18, "elbow": -1, "nod": 15}),
            (7, {"turn": 3 * side, "tilt": -9 * side, "shoulder": 11, "elbow": 6, "nod": 9}),
            (7.6, {"tilt": -8 * side, "shoulder": 13, "elbow": 5, "nod": 10}),
            (10, {"turn": -8 * side, "tilt": 11 * side, "shoulder": -5, "elbow": 14, "nod": 16}),
            (11, {"tilt": 7 * side, "nod": 13}), (13.5, {}),
        ],
        light=[
            (0, fill("yellow", 3.4, back=0.15)),
            (2.8, over(bubbles, glow("yellow", 0.75)), 1),
            (6.25, burst("white", 1, start=8 * side), 0.15),
            (8, fill("yellow", 3, down=True, back=0.18), 0.6),
            (11, glow("warm", 0.35), 2.5),
        ],
        beat=random.uniform(0.46, 0.5) / speed, size=size * random.uniform(0.92, 1.04),
    )
    move = toast.play(robot, "yellow")
    await toast.at(2.4)
    if move.done():
        return
    robot.say(random.choice(("[warmly] To us!", "[excited] Glasses up!")))
    await toast.at(6.4)
    if move.done():
        return
    robot.say("[excited] Cheers!")
    await move
