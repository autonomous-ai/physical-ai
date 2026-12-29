# Drawn by eye: a ballroom in three. Low and travelling on the ONE, two lifts after it, the head arriving late.
# ONE falls on beats 1, 4, 7, 10, 13 and 16. The sweeps differ in length, the accents never leave the beat. The shoulder stays put.
import random

from pai_act.flow import Flow, glow

ROSE, LILAC, IVORY = (1.0, 0.16, 0.2), (0.5, 0.2, 1.0), (1.0, 0.8, 0.45)


def through(keys, at):
    """Where a joint is between its own (beat, degrees): it rests at each."""
    for (a, x), (b, y) in zip(keys, keys[1:]):
        if at < b:
            k = max(0.0, (at - a) / (b - a))
            return x + (y - x) * k * k * (3 - 2 * k)
    return keys[-1][1]


async def music_waltz(robot, size=1.0, speed=1.0):
    """A slow waltz: swoops low and across on the ONE, lifts on two and three, one long glide, a stop, a swoop, a curtsy."""
    side = random.choice((-1, 1))
    much = random.uniform(0.95, 1.0)
    first, second = random.sample((ROSE, LILAC), 2)
    end = 19.0
    # Across and back; from 7 to 10 the long glide; all stops on 10; the last swoop on 13.
    turn = [(0, 0), (0.7, -7), (2.15, 17), (3.1, 14), (5.0, -14), (6.0, -11), (6.9, -19), (10, 20), (11.6, 20), (12.3, 21), (14.2, -19), (15.6, -17), (17.2, 3), (end, 0)]
    elbow = [(0, 0), (1, -15), (2, 1), (2.45, -5), (3, 6), (4, -15), (5, 5), (5.45, 0), (6, 3), (7, -21), (8, -9), (8.4, -11), (9, 1), (9.3, 0), (10, 10), (11.5, 10),
             (13, -20), (14, 1), (14.45, -4), (15, 9), (15.6, 9), (17, -15), (17.5, -13), (end, 0)]
    nod = [(0, 0), (1.25, -3), (2.25, 9), (2.7, 2), (3.25, 14), (4.25, -2), (5.25, 13), (5.7, 7), (6.2, 11), (7.3, -7), (8.25, 4), (8.6, 1), (9.25, 9), (9.55, 7), (10.2, 17), (11.6, 17),
           (12.3, 13), (13.3, -5), (14.25, 9), (14.65, 4), (15.2, 16), (15.8, 14), (17.2, -13), (17.6, -11), (end, 0)]
    tilt = [(0, 0), (1.1, -5), (2.5, 13), (3.4, 10), (5.35, -12), (6.2, -8), (7.3, -12), (10.25, 13), (11.6, 13), (12.6, 13), (14.55, -13), (15.8, -11), (17.4, 3), (end, 0)]

    def shape(at):
        return {
            "turn": through(turn, at) * much * side,
            "elbow": through(elbow, at),
            "nod": through(nod, at),
            "tilt": through(tilt, at) * much * side,
        }

    def lit(colour, since):
        # Full on the ONE, then it swells with the lifts.
        def paint(beat, pixel):
            lift = (through(elbow, since + beat) + 23) / 37
            return glow(colour, max(0.35 + 0.6 * lift, 1 - 0.6 * beat))(beat, pixel)
        return paint

    steps = 76
    await Flow(
        body=[*[(end * n / steps, shape(end * n / steps)) for n in range(1, steps)], (end, {})],
        light=[
            (0, glow("warm", 0.35)),
            (0.85, lit(first, 0.85), 0.3),
            (3.85, lit(second, 3.85), 0.3),
            (6.85, lit(IVORY, 6.85), 0.3),
            (12.85, lit(first, 12.85), 0.3),
            (15.85, glow(IVORY, 0.6), 0.5),
            (17.6, glow("warm", 0.35), 1.2),
        ],
        beat=0.58 / min(max(speed, 0.85), 1.03),
        size=min(size, 1.0),
        follow=0.0,
    ).play(robot, "pink", face="smile")
