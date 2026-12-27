# Learned from: https://www.pexels.com/video/a-man-celebrating-success-6194810/, seconds 0 to 4, by Diva Plavalaguna, Pexels licence.
import random

from pai_act.flow import Flow, breathe, glow, over, run, twinkle


NEEDS = ("body", "light")


async def delight(robot, size=1.0, speed=1.0):
    """Rocks its head from side to side as it rises, then beams up high in a golden sparkle: delighted."""
    side = random.choice((-1, 1))
    # Each pull of the fists is a rock of the head, a step higher than the last. Then one long lift of the chin.
    def rock(way, **arm):
        return {"tilt": 18 * way * side, "turn": -8 * way * side} | arm

    await Flow(
        body=[
            (0.9, rock(1, shoulder=-8, elbow=-12, nod=-3)),
            (2.25, rock(-1, shoulder=0, elbow=0, nod=5)),
            (3.6, rock(1, shoulder=6, elbow=10, nod=8)),
            (4.95, rock(-1, shoulder=11, elbow=19, nod=12)),
            (6.3, {"tilt": 12 * side, "turn": -5 * side, "shoulder": 15, "elbow": 30, "nod": 17}),
            (7.2, {"tilt": 14 * side, "turn": -5 * side, "shoulder": 13, "elbow": 27, "nod": 16}),
            (8.8, {}),
        ],
        light=[
            (0, glow("warm", 0.4)),
            (1.4, run("yellow", 2, width=12, back=0.4, way=side), 0.8),
            (5.6, over(glow("warm", 0.95), twinkle("white", beats=1.8)), 1),
            (7.2, breathe("warm", 0.4, 0.7), 1.5),
        ],
        beat=0.5 / min(speed, 1.9),  # any quicker and the head falls behind its rocks
        size=size,
        follow=0.45,
    ).play(robot)
