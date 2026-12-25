import random


async def in_love(robot, size=1.0, speed=1.0):
    """Draws a heart in the air, then leans close with its head tipped and its pink light beating in pairs."""
    side = random.choice((-1, 1))
    # Trace a heart from its point, then lean in and rest on one cheek.
    point = {"turn": 0, "tilt": 0, "elbow": -12 * size, "nod": -8 * size}

    def lobe(sign):
        return {"turn": sign * 14 * size, "elbow": 11 * size, "nod": 10 * size, "tilt": -sign * 10 * size}

    sway = robot.move(
        point, lobe(side), {"turn": 0, "tilt": 0, "elbow": 4 * size, "nod": 0}, lobe(-side), point,
        {"shoulder": 12 * size, "elbow": -5 * size, "nod": 10 * size, "tilt": 22 * size, "hold": 1.1},
        hold=0.1, pace=speed,
    )
    blush, glow = [(125, 10, 45)], [(255, 86, 160)]
    pulse = [glow, blush, glow, blush, blush, blush, blush, blush]
    robot.light("pink", frames=[blush] + pulse * 6, step_ms=180, beside=sway)
    await sway
