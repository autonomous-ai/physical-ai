import random

from pai_act.flow import Flow, breathe, burst, fill, over, run


async def rock_paper_scissors(robot, size=1.0, speed=1.0):
    """Pumps three times, then throws rock (red tuck), paper (white stretch) or scissors (two cyan snips)."""
    hand = random.choice(("rock", "paper", "scissors"))
    side = random.choice((-1, 1))
    up = {"turn": -5 * side, "tilt": 6 * side, "shoulder": -6, "elbow": 11, "nod": 10}
    down = {"turn": 5 * side, "tilt": -5 * side, "shoulder": 7, "elbow": -9, "nod": -10}
    # Count out three downbeats, hang at the top, then show the hand long enough to answer.
    pumps = [(1, up), (2.3, down), (3.6, up), (4.9, down), (6.2, up), (7.5, down), (8.8, up), (9.5, up)]
    if hand == "rock":
        fist = {"turn": 0, "tilt": 0, "shoulder": -27, "elbow": -30, "nod": -17}
        show = [(11.9, fist), (14.2, fist)]
        light = over(burst("orange", start=16), breathe("red", 0.72, 1))
    elif hand == "paper":
        flat = {"turn": 0, "tilt": 0, "shoulder": 20, "elbow": 6, "nod": -15}
        show = [(11.4, flat), (14.2, flat)]
        light = fill("white", 0.5, back=0.3, level=1)
    else:
        blades = {"turn": 9 * side, "tilt": -11 * side, "shoulder": 8, "elbow": 18, "nod": 7}
        snip = {"turn": -3 * side, "tilt": 3 * side, "nod": -4}
        show = [(10.7, blades), (11.6, snip), (12.5, blades), (13.4, snip), (14.4, blades)]
        light = over(run("cyan", 1.8, back=0.35), run("cyan", 1.8, way=-1))

    reveal = show[0][0]
    game = Flow(
        body=pumps + show + [(16.7, {})],
        light=[
            (0, breathe("warm", 0.35, 1, 2.6)),
            (2, burst("orange", 2, low=0.32), 0.32),
            (4.6, burst("yellow", 2, low=0.32), 0.32),
            (7.2, burst("white", 2, low=0.32), 0.32),
            (reveal - 0.45, light, 0.45),
            (14.5, breathe("warm", 0.38, 0.71), 2),
        ],
        beat=random.uniform(0.45, 0.465) / speed,
        size=size,
    )
    going = game.play(robot, "warm")
    await game.at(1.6)
    if going.done():
        return
    robot.say("[playful, counting steadily] Rock... paper... scissors...")
    await game.at(reveal)
    if going.done():
        return
    if hand == "rock":
        robot.say("[triumphant, deep] Rock!")
    elif hand == "paper":
        robot.say("[bright, airy] Paper!")
    else:
        robot.say("[playful] Scissors! Snip snip!")
    await going
