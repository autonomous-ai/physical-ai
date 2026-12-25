# Learned from: https://mixkit.co/free-stock-video/jealous-girl-hugs-her-boyfriend-who-talks-to-a-friend-25576/
# 7.25–15.25 s, by @arvizum, Mixkit Stock Video Free License. Silent, 8 frames/s.
# Half-second beats. Watch askance (0–3), take the arm (4), lift the face (6),
# lay a cheek on the shoulder (8–10), then straighten and look back at the other person (12).
import random

from pai_act.flow import Flow, breathe, glow, halves, run


async def jealous(robot, size=1.0, speed=1.0):
    """Watches sideways, slips in for a possessive snuggle and shoots a jealous look back."""
    side = random.choice((-1, 1))
    watch = {"turn": -9 * side, "tilt": -16 * side, "shoulder": -7, "elbow": -5, "nod": 1}
    cheek = {"turn": 6 * side, "tilt": 34 * side, "shoulder": 11, "elbow": -11, "nod": 2}
    close = (glow("green", 0.2), breathe("pink", 0.6, 1, 3.5))
    mine = Flow(
        body=[
            (1.5, watch),
            (2.5, watch),
            (4, {"turn": 7 * side, "tilt": -10 * side, "shoulder": 15, "elbow": 0, "nod": 9}),
            (6, {"turn": 19 * side, "tilt": -3 * side, "shoulder": 18, "elbow": 18, "nod": 15}),
            (8.3, cheek),
            (10, cheek),
            (11.9, {"turn": -16 * side, "tilt": 0, "shoulder": 15, "elbow": 7, "nod": -8}),
            (13.5, {"turn": -18 * side, "tilt": -8 * side, "shoulder": 14, "elbow": 3, "nod": -6}),
            (15.7, {}),
        ],
        light=[
            (0, run("green", 4, width=9, back=0.12, way=side)),
            (4.1, halves(*close[::side]), 1.5),
            (6.6, breathe("pink", 0.34, 0.94, 4.6), 2),
            (10.5, halves(*close[::side]), 1.2),
            (12, run("green", 3, width=15, back=0.26, way=-side), 0.7),
            (14, glow("warm", 0.4), 1.7),
        ],
        beat=random.uniform(0.48, 0.5) / speed,
        size=size,
    )
    going = mine.play(robot, "green")
    await mine.at(1.5)
    robot.say("[skeptical] Hmm?")
    await mine.at(8.3)
    robot.say("[possessive, sweetly] Mine.")
    await mine.at(12)
    if random.choice((True, False)):
        robot.say("[sulky] Hmph!")
    else:
        robot.say("[scoffs] Pfft!")
    await going
