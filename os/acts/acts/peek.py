# Drawn by eye: a child behind a table edge. The ring is lit only above an edge nobody sees, as eyes that come up over it.
import itertools
import math
import random

from pai_act.flow import COLOURS, Flow


def over_edge(keys):
    """The ring lit from its top down to an edge; ``keys``: (beat, share of the ring's height that shows, level)."""

    def paint(beat, i):
        (a, open_a, lit_a), (b, open_b, lit_b) = keys[0], keys[0]
        for before, after in itertools.pairwise(keys):
            if beat >= before[0]:
                (a, open_a, lit_a), (b, open_b, lit_b) = before, after
        k = min(1.0, max(0.0, (beat - a) / (b - a))) if b > a else 0.0
        k = k * k * (3 - 2 * k)
        shows, level = open_a + (open_b - open_a) * k, lit_a + (lit_b - lit_a) * k
        depth = (1 - math.cos(math.tau * i / 32)) / 2  # 0 at the top of the ring, 1 at its foot
        share = level * min(1.0, max(0.0, (shows * 1.12 - depth) / 0.12))
        return tuple(c * share for c in COLOURS["yellow"])

    return paint


async def peek(robot, size=1.0, speed=1.0):
    """Ducks out of sight, peeps over an edge with a sliver of its ring, is caught, ducks, dares a longer look, ducks: peek!"""
    side = random.choice((-1, 1))
    w = random.uniform(-0.1, 0.12)  # it never hides equally long
    hid = {"shoulder": 0, "elbow": -28, "nod": -16, "turn": 9 * side, "tilt": 4 * side}
    peep = hid | {"elbow": -26, "nod": 8, "turn": 5 * side, "tilt": -5 * side}
    wary = {"elbow": -18, "nod": 9, "turn": 0, "tilt": -7 * side}
    dare = {"elbow": -8, "nod": 12, "turn": -4 * side, "tilt": -10 * side}
    last = hid | {"elbow": -25, "nod": 10, "turn": 2 * side, "tilt": 7 * side}
    # Down in a flash, never still down there, up again soon: hanging long and still was taken for dozing off.
    a, b, c = 1.2 + w, 4.2 + w, 7.9  # the peep, the longer look, the last peep
    shut = (0.12, 0.4)  # a glimmer stays: it's awake in there
    await Flow(
        body=[
            (0.7, hid),
            (a, hid | {"turn": 3 * side, "nod": -13}),
            (a + 0.7, peep),
            (a + 1.6, peep | {"nod": 11}),
            (a + 2.2, hid),  # caught!
            (a + 2.6, hid | {"turn": 3 * side, "nod": -13}),
            (b, hid | {"turn": 8 * side}),
            (b + 0.75, wary),
            (b + 1.05, wary),  # is it safe?
            (b + 1.6, dare),
            (b + 2.3, dare | {"nod": 14, "elbow": -6}),
            (b + 2.95, hid),
            (b + 3.3, hid | {"turn": 3 * side, "nod": -13}),
            (c, hid),
            (c + 0.6, last),
            (c + 1.5, last | {"nod": 12}),
            (c + 2.7, {}),
        ],
        light=[
            (0, over_edge([
                (0, 1, 0.45), (0.1, 1, 0.45), (0.45, *shut), (a + 0.2, *shut),
                (a + 0.7, 0.3, 0.9), (a + 1.6, 0.38, 0.9), (a + 1.75, *shut), (b + 0.2, *shut),
                (b + 0.75, 0.3, 0.9), (b + 1.1, 0.3, 0.9), (b + 1.6, 0.6, 0.9), (b + 2.3, 0.66, 0.9), (b + 2.5, *shut),
                (c + 0.2, *shut), (c + 0.6, 0.28, 0.9), (c + 1.5, 0.32, 0.9), (c + 2.7, 1, 0.45),
            ])),
        ],
        beat=min(1 / speed, 12.8 / (c + 2.7)),  # one move is at most 13 s on the lamp
        size=size,
        follow=0.1,
    ).play(robot, "yellow")
