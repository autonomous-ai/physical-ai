import random

from pai_act.flow import COIL, Flow, breathe, burst, fill, over, run


async def rock_paper_scissors(robot, size=1.0, speed=1.0):
    """Pumps three times, then throws rock (red fist), paper (white stretch) or scissors (two cyan snips)."""
    hand = random.choice(("rock", "paper", "scissors"))
    side = random.choice((-1, 1))
    up = {"turn": -7 * side, "tilt": 9 * side, "shoulder": -5, "elbow": 16, "nod": 13}
    down = {"turn": 7 * side, "tilt": -8 * side, "shoulder": 10, "elbow": -15, "nod": -14}
    # One amber pulse per downbeat. Save the change of colour for the throw.
    count = [3.6, 7.2, 10.8]
    pumps = [(at + offset, pose) for at in count for offset, pose in ((-1.8, up), (0, down))]
    reveal = 15.5
    if hand == "rock":
        fist = COIL | {"turn": 0, "tilt": 0, "nod": -17}
        show = [(reveal, fist), (18.5, fist)]
        light = breathe("red", 0.92, 1)
    elif hand == "paper":
        flat = {"turn": 0, "tilt": 0, "shoulder": 20, "elbow": 6, "nod": -15}
        show = [(reveal, flat), (18.5, flat)]
        light = fill("white", 0.4, back=0.7, level=1)
    else:
        blades = {"turn": 9 * side, "tilt": -11 * side, "shoulder": 8, "elbow": 18, "nod": 7}
        snip = {"turn": -3 * side, "tilt": 3 * side, "nod": -4}
        show = [(reveal, blades), (16.4, snip), (17.3, blades), (18.2, snip), (19.1, blades)]
        light = over(run("cyan", 1.8, back=0.35), run("cyan", 1.8, way=-1))

    game = Flow(
        body=pumps + [(12.6, up), (13.1, up)] + show + [(21, {})],
        light=[
            (0, breathe("warm", 0.24, 0.48)),
            *((at - 0.3, burst("warm", 2.3, low=0.22), 0.3) for at in count),
            (reveal - 0.4, light, 0.4),
            (19, breathe("warm", 0.38, 0.71), 2),
        ],
        beat=random.uniform(0.45, 0.47) / speed,
        size=size,
    )
    going = game.play(robot, "warm")
    await game.at(count[0])
    robot.say("[playful, counting slowly] Rock... paper...")
    await game.at(count[2])
    robot.say("[playful, expectant] Scissors...")
    await game.at(reveal)
    if hand == "rock":
        robot.say("[triumphant, deep] Rock!")
    elif hand == "paper":
        robot.say("[bright, airy] Paper!")
    else:
        robot.say("[playful] Scissors! Snip snip!")
    await going
