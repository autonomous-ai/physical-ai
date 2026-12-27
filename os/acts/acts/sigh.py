# Learned from: https://mixkit.co/free-stock-video/face-of-a-woman-meditating-on-a-sunny-beach-44522/
# 1.25–11.75 s, @rubenvelasco, Mixkit Stock Video Free License.
import random

from pai_act.flow import Flow, fill, glow

NEEDS = ("body", "light", "voice")
VOICE = "sighs"


async def sigh(robot, size=1.0, speed=1.0):
    """Draws one long breath, holds it a moment, then sinks with its head resting to one side."""
    side = random.choice((-1, 1))
    full = {"shoulder": 16, "elbow": 23, "nod": 5, "tilt": 3 * side, "turn": 4 * side}
    spent = {"shoulder": -7, "elbow": -21, "nod": 7, "tilt": 18 * side, "turn": 12 * side}
    pearl = (1, 0.93, 0.81)
    await Flow(
        body=[
            # Her shoulders climb to her ears and stay there until her lips part.
            (4.5, full),
            (5.6, full),
            # Borrow the sideways release after the breath. Lift the chin as the arm sinks.
            (7.4, {"shoulder": 11, "elbow": 16, "nod": 2, "tilt": 5 * side, "turn": 6 * side}),
            (11, {"shoulder": -2, "elbow": -9, "nod": 3, "tilt": 13 * side, "turn": 10 * side}),
            (15, spent),
            (16, spent),
            (20, {}),
        ],
        light=[
            (0, fill(pearl, 4.5, level=0.78, back=0.24)),
            (5.6, fill(pearl, 9.4, level=0.78, back=0.12, down=True)),
            (16, glow(pearl, 0.3), 4),
        ],
        beat=0.4 / speed,
        size=size,
        follow=0.6,
    ).play(robot, "white")
