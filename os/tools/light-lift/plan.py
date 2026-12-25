"""What each machine plays: [REST, lamps], and a lamp is its cases. The order is mixed, so no kind sits in one stretch."""
import random

COLOURS = ["white", "warm", "red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink"]
DANCES = ["dance_529", "dance_body_wave", "dance_long", "dance_skeleton", "dance_strike_a_pose", "dance_tango", "dance_twist",
          "dance_whistle_bounce"]


def plan(machine):
    mixed = random.Random(26)
    rest = [f"name:{c}:{n}" for c in COLOURS for n in range(6)] + [f"near:{c}:{n}" for c in COLOURS for n in (1, 2, 4, 5)]
    dance = [f"name+{d}:{c}:{n}" for d, c, n in zip(DANCES * 3, COLOURS * 3, [1, 3, 5, 2, 4] * 5)]
    dance += [f"near+{d}:{c}:{n}" for d, c, n in zip(DANCES, COLOURS[3:], [3, 5, 1, 4, 2, 3, 5, 1])]
    still = [f"{k}:{c}:{n}" for k in ("talk", "none") for c, n in zip(COLOURS + COLOURS, [1, 2, 3, 4, 5] * 4)]
    for cases in (rest, dance, still):
        mixed.shuffle(cases)
    if machine < 3:
        return 14, [rest[machine::3]]
    if machine == 3:
        return 14, [dance]
    if machine == 4:
        return 14, [still]
    hour = [f"{k}:{c}:{n}" for k, c, n in zip(["name", "near", "name"] * 3, COLOURS, [3, 2, 5, 1, 4, 3, 5, 2, 1])]
    return 3600, [[case] for case in hour[machine - 5::3]]
