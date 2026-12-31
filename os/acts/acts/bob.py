# Learned from: https://mixkit.co/free-stock-video/a-little-cheerful-girl-jumping-on-the-bed-40423/
# 4.65–8.17 s, @edgarfernandez, Mixkit Stock Video Free License.
import random

from pai_act.flow import Flow, glow


async def bob(robot, size=1.0, speed=1.0):
    """Skips from side to side, a little higher each time, and ends with its chin up: happy, it can't keep still."""
    side = random.choice((-1, 1))

    # She turns to the other side with every jump, and each one goes higher. The arm can't jump as quickly as she does,
    # so it hops a little and the head does the rest.
    def hop(way, higher):
        up = {"shoulder": 6 + higher, "elbow": 9 + 2 * higher, "nod": 10}
        return up | {"turn": 13 * way * side, "tilt": 10 * way * side}

    def land(higher):
        return {"shoulder": 1 + higher, "elbow": -5 + 2 * higher, "nod": 0, "turn": 0, "tilt": 0}

    proud = {"shoulder": 12, "elbow": 24, "nod": 16, "turn": 0}
    warm = glow("warm", 0.4)
    gold = glow("yellow", 0.95)
    await Flow(
        body=[
            (1, land(0)),
            (2, hop(1, 0)),
            (3, land(1)),
            (4, hop(-1, 1)),
            (5, land(2)),
            (6, hop(1, 2)),
            (7, land(3)),
            (8, hop(-1, 3)),
            (9, land(4)),
            (10.4, proud | {"tilt": 12 * side}),
            (12, proud | {"tilt": 14 * side}),
            (14, {}),
        ],
        # Gold on the way up, warm on the way down.
        light=[(0, warm)]
        + [(beat + 0.1, gold if beat % 2 else warm, 0.7) for beat in range(1, 10)]
        + [(12, warm, 1.6)],
        beat=0.38 / speed,
        size=size,
        follow=0.45,
    ).play(robot, "yellow")
