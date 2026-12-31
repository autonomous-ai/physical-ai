# Drawn by eye, in seconds: a disco groove that sinks, a waltz that rises out of it, then a build-up, a dead stop and a party.
# The arm comes up only twice, slowly: in the waltz and after the stop. Head and ring do the dancing; the shoulder stays put.
# Half a ring in the groove, an arc that glides in the waltz, a wheel of colours at the party. What isn't lit is wholly off.
# Three moves, each under 13 s, as the body's time for one may include standing up first. Each join is a still beat, standing,
# where the arm passes its middle on the way up: once in the waltz, once at the party. The light goes on across it.
import random

from pai_act.flow import Flow

OFF = (0.0, 0.0, 0.0)
ORANGE, MAGENTA, TURQUOISE = (1.0, 0.36, 0.0), (1.0, 0.0, 0.42), (0.0, 0.85, 0.62)
LILAC, ROSE, IVORY = (0.45, 0.15, 1.0), (1.0, 0.16, 0.2), (1.0, 0.8, 0.45)
BLUE, WHITE = (0.0, 0.2, 1.0), (1.0, 0.92, 0.85)
PINK, GREEN, YELLOW, CYAN = (1.0, 0.0, 0.4), (0.0, 1.0, 0.15), (1.0, 0.7, 0.0), (0.0, 0.75, 1.0)


def full(colour):
    return lambda at, pixel: colour


def arc(colour, middle, wide, pace=0.0, grows=0.0):
    # So many pixels round a middle one, gliding on and growing by so many a second.
    def paint(at, pixel):
        far = abs((pixel - middle - pace * at + 16) % 32 - 16)
        return colour if far <= min(16.0, (wide + grows * at) / 2) else OFF
    return paint


def wheel(colours, pace):
    # A wedge of each colour, a dark gap between two, all going round.
    each = 32 / len(colours)

    def paint(at, pixel):
        place = (pixel - pace * at) % 32
        return colours[int(place / each)] if place % each < each - 2 else OFF
    return paint


def through(keys, at):
    # Where a joint is between its own (second, degrees): it rests at each.
    for (a, x), (b, y) in zip(keys, keys[1:]):
        if at < b:
            k = max(0.0, (at - a) / (b - a))
            return x + (y - x) * k * k * (3 - 2 * k)
    return keys[-1][1]


async def dance_long(robot, size=1.0, speed=1.0):
    """A long dance in three: a disco groove, a slow sweeping waltz, then a build-up, a dead stop and a wild party."""
    side = random.choice((-1, 1))
    much = random.uniform(0.95, 1.0)
    pace = min(max(speed, 0.96), 1.04)  # any quicker and the head leaves the beat

    def drawn(end, turn, tilt, nod, elbow, light):
        def shape(at):
            return {"turn": through(turn, at) * side * much, "tilt": through(tilt, at) * side * much, "nod": through(nod, at), "elbow": through(elbow, at)}

        steps = round(end / 0.125)
        body = [*[(end * n / steps, shape(end * n / steps)) for n in range(1, steps)], (end, {})]
        return Flow(body=body, light=light, beat=1 / pace, size=min(size, 1.0), follow=0.0)

    def hip(way, colour):  # the half of the ring on the side the hip goes to
        return arc(colour, 24 if way * side > 0 else 8, 16)

    first, second = random.sample((ORANGE, MAGENTA), 2)
    # Two steps and a long point up; three steps and a long point down across; quick steps, and off into the waltz.
    await drawn(
        12.1,
        turn=[(0, 0), (0.55, 14), (0.65, 14), (1.2, -14), (1.35, -14), (2.05, 20), (2.75, 18), (3.35, -14), (3.5, -14), (3.95, 9), (4.35, -9), (4.85, 13), (5.6, -20), (6.3, -18), (6.95, 14), (7.2, 14),
              (8.4, -20), (9.0, -20), (11.0, 20), (11.35, 19), (12.0, 0), (12.1, 0)],
        tilt=[(0, 0), (0.45, 12), (0.6, 12), (1.1, -12), (1.3, -12), (1.95, 14), (2.75, 12), (3.25, -13), (3.45, -13), (3.85, -11), (4.25, 9), (4.75, 12), (5.45, -14), (6.3, -12), (6.8, 13), (7.2, 12),
              (8.3, -13), (9.0, -13), (11.1, 14), (11.35, 13), (11.95, 0), (12.1, 0)],
        nod=[(0, 0), (0.45, 10), (0.8, 1), (1.1, 11), (1.4, 8), (1.95, 17), (2.75, 14), (3.25, 1), (3.5, 5), (3.85, 13), (4.05, 5), (4.3, 14), (4.75, 7), (5.45, -13), (6.3, -10), (6.85, 14), (7.2, 11), (7.7, 3),
             (8.3, 14), (8.9, 13), (9.9, -11), (11.0, 15), (11.3, 15), (11.95, 0), (12.1, 0)],
        elbow=[(0, 0), (1.0, -2), (3.2, -6), (5.6, -15), (6.3, -15), (8.2, -18), (9.4, -18), (12.0, 0), (12.1, 0)],
        light=[
            (0, hip(1, first)), (0.85, hip(-1, second), 0.1), (1.6, full(first), 0.15), (3.0, hip(-1, TURQUOISE), 0.1), (3.65, hip(1, second), 0.1), (4.1, hip(-1, first), 0.1),
            (4.55, hip(1, TURQUOISE), 0.1), (5.2, full(second), 0.15), (6.55, hip(1, first), 0.1),
            (7.6, arc(LILAC, 8 * side, 12), 0.5), (9.1, arc(LILAC, 8 * side, 12, -8 * side), 0.2), (11.1, arc(ROSE, -8 * side, 14), 0.4),
        ],
    ).play(robot, "orange")

    wild = random.sample((PINK, GREEN, YELLOW, CYAN), 4)
    # The waltz sweeps on, high; then lower, smaller, quicker, the ring filling up; all stops, dark; the head flies up, two throws, a pop.
    # The white comes up over more than a third of a second: straight out of the dark it is a hard flash at night.
    await drawn(
        11.5,
        turn=[(0, 0), (0.1, 0), (1.6, -20), (2.5, -18), (3.9, 13), (4.1, 13), (5.0, -15), (5.15, -15), (5.75, 15), (5.9, 15), (6.4, -11), (6.85, 10), (7.2, -8), (7.5, 7), (7.75, -5), (8.0, 0), (9.0, 0),
              (9.6, -14), (9.75, -14), (10.35, 14), (10.5, 14), (11.3, 0), (11.5, 0)],
        tilt=[(0, 0), (0.1, 0), (1.7, -14), (2.6, -12), (4.0, 12), (4.9, -12), (5.1, -12), (5.65, 12), (5.85, 12), (6.3, 10), (6.75, -8), (7.1, 7), (7.4, -6), (7.65, 4), (7.95, 0), (9.0, 0),
              (9.5, -12), (9.7, -12), (10.25, 12), (10.5, 12), (11.2, 0), (11.5, 0)],
        nod=[(0, 0), (0.1, 0), (0.7, -9), (1.7, 17), (2.6, 15), (3.3, -5), (4.0, 12), (4.45, 2), (4.9, 11), (5.3, 4), (5.65, 13), (6.0, 6), (6.35, 14), (6.75, 8), (7.15, 14), (7.5, 9), (7.95, 12), (8.4, 7), (8.95, 5),
             (9.5, 17), (9.85, 8), (10.25, 16), (10.8, -9), (11.25, 0), (11.5, 0)],
        elbow=[(0, 0), (0.1, 0), (1.5, 8), (2.5, 8), (5.6, -8), (8.0, -22), (9.05, -22), (11.35, 0), (11.5, 0)],
        light=[
            (0, arc(ROSE, -8 * side, 14, 8 * side)), (1.5, arc(IVORY, 8 * side, 14, 0, 14), 0.4), (3.5, arc(BLUE, 0, 12, 0, 3), 0.5), (6.1, arc(CYAN, 0, 20, 0, 8), 0.3), (8.0, full(OFF), 0.1),
            (9.05, full(WHITE), 0.4), (9.9, wheel(wild, 9 * side), 0.2), (11.05, full(wild[0]), 0.15),
        ],
    ).play(robot, "pink")

    # Wide throws, the arm still climbing, and one proud pose.
    await drawn(
        7.0,
        turn=[(0, 0), (0.1, 0), (0.8, 20), (1.2, 19), (1.8, -11), (1.95, -11), (2.45, 12), (3.25, -20), (3.6, -19), (4.4, 19), (6.1, 17), (7.0, 0)],
        tilt=[(0, 0), (0.65, 13), (1.2, 11), (1.7, -12), (1.9, -12), (2.35, 12), (3.05, -13), (3.6, -12), (4.25, 13), (6.1, 11), (7.0, 0)],
        nod=[(0, 0), (0.6, 16), (1.2, 13), (1.75, -10), (2.35, 13), (3.05, -14), (3.6, -12), (4.25, 17), (5.1, 13), (5.7, 17), (6.1, 16), (7.0, 0)],
        elbow=[(0, 0), (0.1, 0), (1.4, 8), (5.9, 8), (7.0, 0)],
        light=[
            (0, full(wild[0])), (1.5, wheel(wild[::-1], -9 * side), 0.2), (2.8, full(wild[1]), 0.15), (4.0, full(YELLOW if wild[1] != YELLOW else PINK), 0.15), (4.8, wheel(wild, 7 * side), 0.2),
        ],
    ).play(robot, "yellow")
