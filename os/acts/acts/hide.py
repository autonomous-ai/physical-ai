# Learned from: https://commons.wikimedia.org/wiki/File:Black-tailed_prairie_dog_(Cynomys_ludovicianus)_burrowing.webm, seconds 1.5 to 8, by Eric Kilby, CC BY-SA 2.0
# Half-second beats. Nose goes under at 2 while the back is still high.
# Just a sliver at 5, a false start at 7, then the nose comes out first.
import random

from pai_act.flow import CURL, Flow, breathe, fill, glow


NEEDS = ("body", "light")


async def hide(robot, size=1.0, speed=1.0):
    """Lowers its head slowly to one side and looks halfway back: shy."""
    side = random.choice((-1, 1))
    hidden = CURL | {"turn": 21 * side, "shoulder": -6}
    shy = Flow(
        body=[
            (1.4, {"turn": -7 * side, "shoulder": 6, "elbow": 11, "nod": 5}),
            (2.2, {"turn": 7 * side, "shoulder": 10, "nod": -12}),
            (4.4, hidden), (6.5, hidden),
            (7.2, {"nod": -6, "turn": 13 * side}), (8, hidden),
            (9.5, {"turn": 10 * side, "nod": 1}),
            (11, {"shoulder": -10, "elbow": -12, "nod": 3}),
            (11.6, {"nod": 0}), (13, {}),
        ],
        light=[
            (0, glow("warm", 0.32)),
            (0.6, glow("pink", 0.78), 1.2),
            (2, fill("pink", 2.5, down=True, back=0.015), 0.3),
            (6.5, breathe("pink", 0.015, 0.24, 1.5), 0.2),
            (8, fill("pink", 2.6, level=0.62, back=0.015), 0.5),
            (11, glow("warm", 0.32), 2),
        ],
        beat=random.uniform(0.46, 0.5) / speed, size=size * random.uniform(0.94, 1),
    )
    await shy.play(robot, "pink")
