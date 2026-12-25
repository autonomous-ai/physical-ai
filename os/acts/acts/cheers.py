import random

from pai_act.flow import CHIN_UP, LEAN, Flow, burst, fill, glow, over, twinkle


async def cheers(robot, size=1.0, speed=1.0):
    """Lifts a glass of golden light, reaches out to clink rims, then tips back for a long sip."""
    side = random.choice((-1, 1))
    raised = {"turn": 11 * side, "tilt": 8 * side, "shoulder": -8, "elbow": 14, "nod": 5}
    clink = LEAN | {"turn": 0, "tilt": -13 * side}
    bubbles = twinkle("white", low=0, high=0.8, beats=2, share=0.15)
    toast = Flow(
        body=[
            (1.5, raised), (2.2, raised),
            (4, {"turn": 6 * side, "shoulder": -18, "elbow": 5, "nod": 0}),
            (6.3, clink), (7, clink),
            (7.8, {"shoulder": 12, "elbow": 6, "tilt": -8 * side}),
            (10.8, CHIN_UP | {"turn": -9 * side, "tilt": 13 * side}),
            (12.5, {"turn": 0, "shoulder": 6, "tilt": 6 * side}), (15, {}),
        ],
        light=[
            (0, fill("yellow", 2, back=0.15)),
            (2, over(bubbles, glow("yellow", 0.75)), 1),
            (6.1, burst("white", 1.5, start=8 * side), 0.15),
            (7, glow("yellow"), 0.65),
            (8, fill("yellow", 4.5, down=True, back=0.12), 0.45),
            (12.5, glow("warm", 0.35), 2.5),
        ],
        beat=random.uniform(0.46, 0.495) / speed, size=size * random.uniform(0.95, 1.04),
    )
    move = toast.play(robot, "yellow")
    await toast.at(1.5)
    robot.say(random.choice(("[warmly] To us!", "[excited] Cheers!")))
    await toast.at(6.5)
    robot.say("[bright, high pitched] Ting!")
    await toast.at(12)
    robot.say("[satisfied] Ahh.")
    await move
