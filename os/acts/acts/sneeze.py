import random

from pai_act.flow import Flow, breathe, burst, glow, over, twinkle


async def sneeze(robot, size=1.0, speed=1.0):
    """Ah... ahh... its head goes back and back, its light swells, it holds its breath, and CHOO: down it goes in a spray of light. Then a sniff."""
    side = random.choice((-1, 1))
    first = {"shoulder": 2, "elbow": 12, "nod": 7, "tilt": 6 * side}
    dip = {"shoulder": 2, "elbow": 5, "nod": 1, "tilt": 4 * side}
    back = {"shoulder": 0, "elbow": 20, "nod": 17, "tilt": 10 * side}
    choo = {"shoulder": 13, "elbow": -13, "nod": -16, "turn": 0, "tilt": 0}
    dazed = {"shoulder": 0, "elbow": -6, "nod": -4}
    fit = Flow(
        body=[
            (1.5, first), (2.3, dip),
            (4.6, back), (5.8, back | {"elbow": 21}),  # it holds its breath
            (7.5, choo), (7.9, choo),
            (9.6, dazed), (10.5, dazed | {"tilt": 13 * side}), (11.4, dazed | {"tilt": -13 * side}), (12.3, dazed | {"tilt": 0}),
            (14.2, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (0.6, glow("warm", 0.65), 1), (1.8, glow("warm", 0.35), 0.5),
            (2.5, glow("white", 1.0), 2.6),
            (6.7, over(burst("white", 1.8, low=0.0, start=16), twinkle("cyan", low=0.0, high=0.8, beats=1.6, share=0.3)), 0.2),
            (8.8, glow("off"), 0.8),
            (10.6, breathe("warm", 0.1, 0.45, 7), 1.5),
        ],
        beat=0.44 / speed,
        size=size,
        follow=0.6,
    )  # fmt: skip
    going = fit.play(robot, "white")
    await fit.at(0.6)
    robot.say("[breathing in, about to sneeze] Ah... ahh... AHHH...")
    await fit.at(6.6)
    robot.say("[sneezes loudly] CHOO!")
    await fit.at(11)
    robot.say(random.choice(("[sniffs] Oh.", "[sniffles, sheepish] Mm. Bless me.")))
    await going
