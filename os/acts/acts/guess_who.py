import random

from pai_act.motion import STEP_MS


async def guess_who(robot, size=1.0, speed=1.0):
    """Hides its face in the dark, tries each side, then looks up with a golden grin. Guess who?"""
    reach = min(size, 1.12)
    side = random.choice((-1, 1)) * reach
    tucked = {"shoulder": 14 * reach, "elbow": -27 * reach, "nod": -15 * reach}
    poses = [
        tucked | {"hold": random.uniform(0.35, 0.55)},
        {"turn": 19 * side, "tilt": 15 * side, "nod": 4 * reach, "hold": 0.5},
        {"turn": -19 * side, "tilt": -15 * side, "hold": 0.6},
        {"turn": 0, "tilt": 0, "nod": -15 * reach, "hold": 0.15},
        {"shoulder": 12 * reach, "elbow": 22 * reach, "nod": 7 * reach, "hold": 0.8},
    ]
    # Keep the reveal on the lift even when a faster move reaches the arm's speed limit.
    frames = robot.library.moves(poses, pace=speed)[0]
    game = robot.move(*poses, pace=speed)
    dark = [(0, 0, 0)]
    reveal = [dark] * 7 + [[(52, 24, 0)], [(245, 175, 12)], [(255, 204, 28)]]
    robot.light("yellow", frames=reveal, step_ms=round((len(frames) - 1) * STEP_MS / len(reveal)), beside=game)
    await game
