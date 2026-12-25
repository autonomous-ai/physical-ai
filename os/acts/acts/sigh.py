# Learned from: https://mixkit.co/free-stock-video/face-of-a-woman-meditating-on-a-sunny-beach-44522/
# 1.25–8.75 s, @rubenvelasco, Mixkit Stock Video Free License.
from pai_act.flow import Flow, fill, glow

VOICE = "sighs"


async def sigh(robot, size=1.0, speed=1.0):
    """Draws in a breath and lets it out slowly until the whole arm sinks, chin settling last."""
    # Her shoulders rise almost to her ears, then a fraction more. Her chin stays tucked.
    full = {"shoulder": 19, "elbow": 25, "nod": 3}
    empty = {"shoulder": -9, "elbow": -31, "nod": -17}
    pearl = (1, 0.93, 0.81)
    await Flow(
        body=[
            (3, {"shoulder": 17, "elbow": 21, "nod": 0}),
            (4, full),
            (5, full),
            # Her lips part first. The shoulders let go over twice as long as they took to rise.
            (6.2, {"shoulder": 17, "elbow": 23, "nod": -7}),
            (10, {"shoulder": 3, "elbow": -7, "nod": -12}),
            (14, empty),
            (16, empty),
            (19, {}),
        ],
        light=[
            (0, fill(pearl, 4, level=0.85, back=0.22)),
            (5, fill(pearl, 9, level=0.85, back=0.08, down=True)),
            (16, glow(pearl, 0.3), 3),
        ],
        beat=0.32 / speed,
        size=size,
    ).play(robot, "white")
