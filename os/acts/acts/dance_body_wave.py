# Learned from: https://commons.wikimedia.org/wiki/File:Popping_dancer.gif, 17.5–27.1 s.
# GIF by Fabrice Tiercelin, CC BY 3.0 (https://creativecommons.org/licenses/by/3.0/).
from pai_act.flow import Flow, glow


NEEDS = ("body", "light")


def ripple(beat, pixel):
    # Two sides of one wave. They meet at the crown, pause there and roll down together.
    up = min(1, beat / 5.4, max(0, (14 - beat) / 5.4))
    crest = 16 * up * up * (3 - 2 * up)
    shine = max(0, 1 - abs(abs(pixel - 16) - crest) / 7) ** 2
    return 0.05 * shine, 0.03 + 0.97 * shine, 0.28 + 0.4 * up + 0.32 * shine


async def dance_body_wave(robot, size=1.0, speed=1.0):
    """Sends a ripple from foot to chin and rolls it back down, a dance with a blue wave of light following it."""
    low = {"turn": -21, "shoulder": -21, "elbow": -29, "nod": 5, "tilt": 14}
    await Flow(
        body=[
            # Load the foot. The knee has already started up when the chin dips.
            (1, {"turn": 13, "shoulder": 5, "elbow": 3, "nod": 3}),
            (2, {"turn": 20, "shoulder": -9, "elbow": -9, "nod": 0, "tilt": 8}),
            (3, {"turn": 10, "shoulder": -4, "elbow": -13, "nod": -12, "tilt": 5}),
            # The shoulder, then the elbow, then the head as the wave reaches the crown.
            (4.5, {"turn": -14, "shoulder": 16, "elbow": 5, "nod": -7, "tilt": -10}),
            (6, {"turn": -11, "shoulder": 21, "elbow": 29, "nod": -3, "tilt": -12}),
            (7.5, {"turn": 8, "shoulder": 13, "elbow": 30, "nod": 17, "tilt": 5}),
            # Let the head circle above the sinking arm.
            (9.5, {"turn": 21, "shoulder": 7, "elbow": 17, "nod": -5, "tilt": 13}),
            (11, {"turn": 7, "shoulder": 11, "elbow": 21, "nod": 15, "tilt": 3}),
            (12, {"turn": 0, "shoulder": 9, "elbow": 12, "nod": 6, "tilt": -4}),
            (13, {"turn": -6, "shoulder": 4, "elbow": 7, "nod": 13, "tilt": -7}),
            # Fold back through the arm to the other foot. Catch the weight on beat 16.
            (14.5, {"turn": -11, "shoulder": -1, "elbow": -10, "nod": -7, "tilt": 2}),
            (15.75, low),
            (17, {"turn": -20, "shoulder": -15, "elbow": -23, "nod": 13, "tilt": 2}),
            (18.5, {"turn": -13, "shoulder": -6, "elbow": -10, "nod": 1, "tilt": -8}),
            (20, {"turn": -7, "shoulder": 7, "elbow": 3, "nod": 9, "tilt": -12}),
            (22, {"turn": 16, "shoulder": 5, "elbow": 7, "nod": 3, "tilt": 8}),
            (23.7, {}),
        ],
        light=[
            (0, glow("purple", 0.35)),
            (1.5, ripple, 0.6),
            (16.25, glow("cyan", 0.4), 2.25),
            (20, glow("cyan", 0.2), 3.7),
        ],
        beat=0.4 / speed,
        size=size,
    ).play(robot, "blue")
