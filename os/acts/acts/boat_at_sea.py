import math
import random

from pai_act.flow import Flow, burst, glow, over


async def boat_at_sea(robot, size=1.0, speed=1.0):
    """Rolls from port to starboard, a line of sea foam tipping across the ring on each swell."""
    side = random.choice((-1, 1))

    def waterline(beat, pixel):
        roll = side * math.sin(math.pi * beat / 4)
        height = math.cos(math.tau * pixel / 32 + roll * 0.8)
        water = min(1, max(0, 0.5 - 4 * height))
        foam = max(0, 1 - abs(height) * 4)
        return 0.75 * foam, 0.26 * water + 0.7 * foam, water + foam

    port = {"turn": 13 * side, "tilt": -19 * side, "shoulder": 4, "elbow": 14, "nod": 8}
    level = {"turn": 0, "tilt": 0, "shoulder": 0, "elbow": 4, "nod": 10}
    sea = Flow(
        body=[
            (2, port), (4, level), (4.4, level),
            (6.2, {"turn": -16 * side, "tilt": 24 * side, "shoulder": 9, "elbow": 26, "nod": 12}),
            (8, level), (10, port), (12, level),
            (14, {"turn": -8 * side, "tilt": 13 * side, "shoulder": 3, "elbow": 10, "nod": 7}),
            (16, {}),
        ],
        light=[
            (0, waterline),
            (6, over(burst("cyan", 1.8, start=8 * side), waterline), 0.3),
            (8, waterline, 0.8),
            (13, glow("warm", 0.35), 3),
        ],
        beat=random.uniform(0.45, 0.48) / speed, size=size * random.uniform(0.92, 1.05),
    )
    move = sea.play(robot, "blue")
    await sea.at(1)
    if move.done():
        return
    robot.say(random.choice(("[playful] Ahoy!", "[cheerful] All aboard!")))
    await sea.at(6)
    if move.done():
        return
    robot.say("[laughs] Whoa!")
    await move
