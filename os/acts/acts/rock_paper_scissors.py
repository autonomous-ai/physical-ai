# Learned from: https://www.pexels.com/video/men-playing-rock-paper-scissors-7539233/, seconds 8.25 to 15.75, by Darina Belonogova, Pexels License
import random

from pai_act.flow import Flow, breathe, burst, fill, over, run


async def rock_paper_scissors(robot, size=1.0, speed=1.0):
    """Leans in to play, pumps three times while rising, then holds a red fist, a white sheet or cyan scissors."""
    hand = random.choice(("rock", "paper", "scissors"))
    side = random.choice((-1, 1))
    # The skater on the right straightens while the fist pumps. Let the chin play the wrist.
    lean = {"turn": 14 * side, "tilt": -9 * side, "shoulder": 15, "elbow": -16, "nod": 10}
    back = {"turn": -6 * side, "tilt": 6 * side, "shoulder": -3, "elbow": 10, "nod": 6}
    lift = min(12, 12 / (size * speed))
    roll = {"sway": 4 * side, "side": 0.5, "throw": 0.4, "dip": lift / 5}
    pulses = [(at - 0.3, burst("warm", beats=0.65, low=0.18, start=16), 0.23) for at in (3, 4, 5)]

    if hand == "rock":
        show = {"turn": 0, "tilt": 0, "shoulder": -25, "elbow": -29, "nod": -16}
        light = breathe("red", 0.93, 1)
    elif hand == "paper":
        show = {"turn": 0, "tilt": 0, "shoulder": 20, "elbow": 6, "nod": -14}
        light = fill("white", 0.35, back=0.75, level=1)
    else:
        show = {"turn": 10 * side, "tilt": -21 * side, "shoulder": 9, "elbow": 23, "nod": 6}
        light = over(run("cyan", 1.8, back=0.32), run("cyan", 1.8, back=0.32, way=-1))

    # Start closing the fist on the last pump so the low point lands on the word.
    last = {"nod": 0, "dip": 0, "sway": 0}
    if hand == "rock":
        last.update(shoulder=-6, elbow=-7)
    game = Flow(
        body=[
            (1.9, lean),
            (2.5, {"turn": 8 * side, "tilt": 0, "shoulder": 11, "elbow": -5, "nod": lift} | roll),
            (3, {"nod": 0}),
            (3.5, {"shoulder": 6, "elbow": 2, "nod": lift}),
            (4, {"nod": 0}),
            (4.5, {"turn": 0, "shoulder": 3, "elbow": 8, "nod": lift}),
            (5, last),
            (5.9, show),
            (7.5, show),
            (9, back),
            (10.75, {}),
        ],
        light=[
            (0, breathe("warm", 0.26, 0.65)),
            *pulses,
            (5.82, light, 0.18),
            (7.6, breathe("warm", 0.36, 0.86), 1.8),
        ],
        beat=0.6875 / speed,
        size=size,
        follow=0.5,
    )
    going = game.play(robot, "warm")
    await game.at(3)
    robot.say("[rhythmic, playful] Rock, paper...")
    await game.at(5)
    robot.say("[expectant] Scissors!")
    await game.at(6)
    if hand == "rock":
        robot.say("[triumphant, deep] Rock!")
    elif hand == "paper":
        robot.say("[bright, airy] Paper!")
    else:
        robot.say("[playful] Scissors!")
    await going
