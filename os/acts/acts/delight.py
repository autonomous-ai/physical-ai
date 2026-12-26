# Learned from a silent film of 1925, public domain, picture by picture: somebody who has just been told
# yes. A moment's disbelief, a hop, a dip, the leap, down, another, and then up under the roof.
# Times are seconds.
import random

from pai_act.flow import Flow, burst, glow, over, run, twinkle


async def delight(robot, size=1.0, speed=1.0):
    """Turns to you, hops, crouches and leaps for joy, again and higher, then stands up tall and hops on the spot in a golden sparkle: delighted."""
    side = random.choice((-1, 1))
    gold = (1, 0.72, 0.1)

    def up(high, way=0.0, **more):
        """So high (-1 crouched, 1.7 on its toes), the head thrown to a side and the base the other way."""
        arm = {"shoulder": 13 * high, "elbow": 17 * high, "nod": max(-8, min(13, 5 + 12 * high))}
        return arm | {"turn": -5 * way * side, "tilt": 20 * way * side, "sway": 0} | more

    await Flow(
        body=[
            (0.4, {"turn": 12 * side, "tilt": 15 * side, "nod": 3}),  # still looking after them
            (0.62, {"turn": 12 * side, "tilt": 15 * side, "nod": 3}),
            (1.06, up(0.05)),  # to you: did you hear that?
            (1.38, up(0.35, -0.2)),
            (1.6, up(0.1)),
            (1.87, up(0.5, 0.2)),  # a hop
            (2.26, up(-0.28, 0.1)),
            (2.64, up(0.7, -0.3)),  # the leap
            (3.36, up(-1.2, 0)),
            (3.62, up(-0.95, 0.35)),  # down there it cannot keep still
            (3.84, up(-1, -0.2)),
            (4.02, up(-0.75, 0)),
            (4.46, up(0.55, 0.2)),  # and again
            (5.1, up(-0.85, 0)),
            (5.32, up(-0.7, 0.3)),
            (5.54, up(-0.5, -0.1)),
            (6.3, up(1.3, -0.3)),  # up under the roof, hopping on the spot, quicker and quicker
            (6.65, up(0.9, -0.3)),
            (6.97, up(1.6, 0)),
            (7.27, up(1.05, 0.2)),
            (7.55, up(1.7, 0.4)),
            (7.8, up(1.25, 0.4)),
            (8.05, up(1.8, 0.2)),
            (8.3, up(1.35, 0)),
            (8.6, up(1.9, -0.4)),
            (9.35, up(0.2, -0.7)),  # and to you, with the head on one side
            (9.65, up(0.6, -0.8)),
            (10.0, up(0.15, -0.5)),
            (10.7, {}),
        ],
        light=[
            (0, glow("warm", 0.35)),
            (1.0, glow("warm", 0.7), 0.4),
            (1.75, burst(gold, 1.2, low=0.4, start=16), 0.12),
            (2.5, burst(gold, 1.3, low=0.45, start=16), 0.12),
            (4.25, burst(gold, 1.3, low=0.5, start=16), 0.12),
            (5.2, run(gold, 1.0, width=14, back=0.4, way=side), 0.6),
            (6.0, over(glow(gold, 0.95), twinkle("white", high=1, beats=0.8, share=0.5)), 0.5),
            (8.6, burst(gold, 1.2, low=0.5, start=16), 0.12),
            (10.2, glow("warm", 0.5), 0.6),
        ],
        beat=1 / speed,
        size=size,
        follow=0.2,
    ).play(robot, "yellow")
