# Learned from: https://commons.wikimedia.org/wiki/File:RAF_C-17_being_marshalled_at_Heathrow.ogv, seconds 14.5 to 21.5, by Simon Boddy, CC BY-SA 2.0
import math
import random

from pai_act.flow import Flow, breathe, burst, over


async def come_here(robot, size=1.0, speed=1.0):
    """Beckons in short pulls, scoops a pair of lights all the way in and waits with its head cocked."""
    side = random.choice((-1, 1))
    # The marshaller steps back while the paddles open on 1, 3, 5, 7 and close on 2, 4, 6, 8.
    offer = {"shoulder": 10, "elbow": -5, "nod": 3, "sway": side * 4, "side": 2}
    pull = {"shoulder": -5, "elbow": 7, "nod": 12}
    low = {"shoulder": 18, "elbow": -20, "nod": 0, "turn": -7 * side, "tilt": 5 * side, "sway": 0}
    catch = {"shoulder": -18, "elbow": 9, "nod": 2, "turn": 8 * side, "tilt": -12 * side}

    def paddles(beat, i):
        # At 9.7 the hands swing low and wide, then meet overhead at 12.
        if beat <= 8:
            spread = 2 + 4 * (1 - math.cos(math.pi * beat))
        elif beat < 9.7:
            spread = 9 - 7 * math.cos(math.pi * (beat - 8) / 1.7)
        else:
            spread = 8 + 8 * math.cos(math.pi * min(1, (beat - 9.7) / 2.3))
        ribbon = max(0, 1 - abs(min(i, 32 - i) - spread) / 6)
        return 0.35 + 0.65 * ribbon, 0.11 + 0.71 * ribbon, 0.02 + 0.3 * ribbon

    beckon = Flow(
        body=[
            *((beat, offer if beat % 2 else pull) for beat in range(1, 9)),
            (9.7, low),
            (12, catch),
            (12.8, catch),
            (14.1, {"turn": 0, "shoulder": -3, "elbow": 12, "tilt": -20 * side, "nod": 12}),
            (16, {}),
        ],
        light=[
            (0, paddles),
            (11.7, over(burst("white", 1.6), breathe("warm", 0.72, 1)), 0.3),
            (13, breathe("warm", 0.46, 1, 4), 1.2),
        ],
        beat=0.4375 / speed,
        size=size * random.uniform(0.96, 1),
    )
    going = beckon.play(robot, "warm")
    await beckon.at(2)
    robot.say("[whispers, playful] Psst!")
    await beckon.at(11.9)
    robot.say("[beckoning, bright] C'mere!")
    await beckon.at(14.1)
    robot.say("[hopeful] Hmm?")
    await going
