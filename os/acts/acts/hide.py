# After the acts team's hide (a prairie dog going under). Half-second beats.
# Tucked away it breathes; a peek too early sends it back in deeper; the second one stays.
import random

from pai_act.flow import CURL, Flow, fill, glow


async def hide(robot, size=1.0, speed=1.0):
    """Tucks its head down to one side, peeks out, ducks back in, then comes out slowly with its head tilted: shy."""
    side = random.choice((-1, 1))
    hidden = CURL | {"turn": 20 * side, "shoulder": -6, "tilt": 4 * side}
    snug = hidden | {"elbow": -26, "nod": -14, "tilt": 2 * side}
    peek = {"elbow": -22, "nod": -2, "turn": 8 * side, "tilt": -5 * side}
    await Flow(
        body=[
            (1.2, {"turn": -6 * side, "shoulder": 3, "elbow": 10, "nod": 5, "tilt": -4 * side}),
            (2.2, {"turn": 7 * side, "shoulder": 3, "nod": -12, "tilt": 3 * side}),
            (4.2, hidden),
            (5.2, snug),
            (6.1, hidden),
            (7.3, peek),
            (8.1, peek),
            (8.9, hidden),
            (10, hidden | {"nod": -15}),
            (11.4, {"shoulder": -4, "elbow": -16, "nod": 3, "turn": 5 * side, "tilt": -8 * side}),
            (12.6, {"shoulder": -4, "elbow": -14, "nod": 4, "turn": 4 * side, "tilt": -9 * side}),
            (14.4, {}),
        ],
        # Out as the head goes under, a little with its breath, up with each peek, out again with the duck.
        light=[
            (0, glow("warm", 0.32)),
            (0.2, glow("pink", 0.8), 1),
            (2, fill("pink", 2.2, level=0.8, down=True, back=0.03), 0.3),
            (4.2, glow("pink", 0.14), 1),
            (5.2, glow("pink", 0.03), 0.9),
            (6.1, fill("pink", 1.2, level=0.5, back=0.03), 0.2),
            (8.1, glow("pink", 0.03), 0.7),
            (10, fill("pink", 1.5, level=0.8, back=0.03), 0.3),
            (12.6, glow("warm", 0.32), 1.8),
        ],
        beat=random.uniform(0.46, 0.5) / max(speed, 0.58),  # no slower: one move is at most 13 s on the lamp
        size=size * random.uniform(0.94, 1),
    ).play(robot, "pink", face="shy")
