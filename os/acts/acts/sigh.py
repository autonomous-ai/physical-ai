# Learned from: https://mixkit.co/free-stock-video/face-of-a-woman-meditating-on-a-sunny-beach-44522/
# 1.25–8.75 s, @rubenvelasco, Mixkit Stock Video Free License.
from pai_act.flow import CHIN_UP, Flow, fill, glow

VOICE = "sighs"


async def sigh(robot, size=1.0, speed=1.0):
    """Draws in a deep breath, holds it, then lets it out in one long sigh, chin settling last."""
    # Her shoulders rise, catch a little more air and pause. Her lips part before the shoulders let go.
    empty = {"shoulder": -12, "elbow": -20, "nod": -14}
    await Flow(
        body=[
            (3, {"shoulder": 13, "elbow": 24, "nod": 6}),
            (4, CHIN_UP),
            (5.6, CHIN_UP),
            (6.7, {"shoulder": 13, "elbow": 27, "nod": 6}),
            (11.6, empty),
            (13, empty),
            (15.4, {}),
        ],
        light=[
            (0, fill("warm", 4, level=0.88, back=0.22)),
            (5.6, fill("warm", 6.2, level=0.88, back=0.15, down=True)),
            (13, glow("warm", 0.33), 2.4),
        ],
        beat=0.3 / speed,
        size=size,
    ).play(robot)
