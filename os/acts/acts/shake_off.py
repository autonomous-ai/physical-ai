import random

from pai_act.flow import Flow, breathe, burst, fill, over, run, twinkle


async def shake_off(robot, size=1.0, speed=1.0):
    """Crouches, holds still, then shakes itself from the hips to the head like a wet dog, drops of light flying off."""
    side = random.choice((-1, 1))
    long = random.choice((5, 6))  # beats it shakes
    low = {"shoulder": -26, "elbow": -30, "nod": -14, "turn": 8 * side, "tilt": 12 * side}
    shake = Flow(
        body=[
            (2, low),
            (3, low),  # still: here it comes
            (4.5, {"shoulder": -6, "elbow": 4, "nod": 4, "turn": 0, "tilt": 0, "sway": 11, "throw": 0.5, "side": 0.9}),
            (3 + long, {"shoulder": 20, "elbow": 30, "nod": 12, "sway": 13}),
            (5 + long, {"shoulder": 16, "elbow": 27, "nod": 14, "tilt": 10 * side, "sway": 0}),
            (6 + long, {"nod": 12}),  # and holds its face up: better
            (8.5 + long, {}),
        ],
        light=[
            (0, fill("blue", 2.5, level=0.8, back=0.2)),
            (3.2, over(burst("cyan", 3), run("cyan", 1.8, back=0.3), twinkle("white", beats=2)), 0.3),
            (4 + long, twinkle("cyan", low=0.25), 1.5),
            (5.5 + long, breathe("warm", 0.45, 0.9), 1.5),
        ],
        beat=0.42 / speed,
        size=size,
    )
    going = shake.play(robot, "cyan")
    await shake.at(3.6)
    robot.say(random.choice(("[playful growl] Brrrrrrr!", "[shivers, playful] Bububububrrr!")))
    await shake.at(5 + long)
    robot.say("[relieved, soft] Aah.")
    await going
