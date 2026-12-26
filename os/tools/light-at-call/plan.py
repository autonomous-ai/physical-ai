"""The hundred calls of "You call it, and its light lifts at once": six kinds, each case on the light a person set. Beside them moments at which nobody
calls, which are not in the hundred: the reader must see nothing there. LAMPS: the cases of each virtual lamp; MACHINES: which lamps play on which."""
import random
SHOWS = ["light_show", "light_show_calm", "light_show_music"]
TOPICS = ["sea", "moon", "desert", "garden", "river", "forest", "harbour", "kitchen", "train", "bridge", "island", "market", "library", "mountain", "bakery",
          "orchard", "station", "castle", "meadow", "valley", "lighthouse", "museum", "village", "canal", "glacier", "volcano", "prairie", "lagoon", "theatre",
          "windmill", "quarry", "vineyard", "beach", "tunnel", "tower", "stadium", "airport", "factory", "temple", "palace"]


def hundred():
    dice = random.Random(12964); topics = iter(TOPICS); out = []
    def add(kind, before, light, **more):
        if before in ("answer", "speaks"): more["topic"] = next(topics)
        if before == "answer": more["wait"] = round(dice.uniform(1, 4), 1)
        if before == "speaks": more["wait"] = round(dice.uniform(3, 9), 1)
        if before == "show": more["wait"] = round(dice.uniform(3, 12), 1)
        out.append(dict(kind=kind, before=before, light=light, **more))
    for light in [("white", 5), ("warm", 1), ("red", 3), ("blue", 4), ("green", 2), ("pink", 0), ("cyan", 5), ("orange", 3), ("yellow", 4)]: add("rest", "quiet", light)
    for light, mark in [(("white", 5), "warm"), (("white", 5), "dim"), (("white", 3), "warm"), (("white", 4), "warm"), (("warm", 4), "lift"), (("blue", 4), "warm"),
                        (("purple", 2), "warm"), (("warm", 3), None)]: add("rest", "answer", light, mark=mark)
    lights = [("white", 5), ("warm", 2), ("blue", 3), ("white", 3), ("red", 4), ("warm", 5), ("green", 1), ("white", 1), ("purple", 5), ("orange", 0), ("white", 4),
              ("cyan", 2), ("warm", 3), ("pink", 4), ("yellow", 5), ("white", 2), ("warm", 1)]
    for n, light in enumerate(lights): add("show", "show", light, act=SHOWS[n % 3])
    marks = ["warm", None, "dim", None, "lift", None, "warm", None, "warm", None, "warm", None, "dim", None, "lift", None, "warm"]
    for light, mark in zip(lights, marks): add("speaks", "speaks", light, mark=mark)
    for light in [("warm", 1), ("white", 1), ("warm", 2), ("white", 2), ("warm", 0), ("white", 0), ("red", 1), ("orange", 2), ("blue", 1), ("purple", 2), ("yellow", 1), ("pink", 1)]:
        add("dark", "quiet", light)
    for light, mark in [(("warm", 1), "warm"), (("white", 2), "dim"), (("white", 1), "warm"), (("warm", 2), None), (("orange", 1), "warm")]: add("dark", "answer", light, mark=mark)
    for light in [("white", 5), ("white", 4), ("white", 3), ("warm", 5), ("warm", 4), ("warm", 3), ("blue", 3), ("green", 4), ("red", 5), ("cyan", 3), ("pink", 3)]:
        add("day", "quiet", light)
    for light, mark in [(("white", 5), "warm"), (("white", 4), "warm"), (("white", 3), "dim"), (("warm", 5), "warm"), (("cyan", 4), "warm")]: add("day", "answer", light, mark=mark)
    for light in [("white", 5), ("white", 4), ("white", 3), ("white", 2), ("white", 1), ("warm", 5), ("warm", 4), ("warm", 3), ("warm", 2), ("warm", 1), ("warm", 0), ("red", 2),
                  ("blue", 5), ("green", 3), ("purple", 1), ("yellow", 4)]: add("hour", "hour", light)
    nobody = [dict(kind="nobody", before="quiet", light=("white", 3), nobody=True), dict(kind="nobody", before="quiet", light=("warm", 1), nobody=True),
              dict(kind="nobody", before="answer", light=("white", 5), mark="warm", topic="fountain", wait=2.0, nobody=True),
              dict(kind="nobody", before="answer", light=("blue", 2), mark="warm", topic="chapel", wait=3.0, nobody=True),
              dict(kind="nobody", before="speaks", light=("white", 4), topic="reef", wait=5.0, nobody=True),
              dict(kind="nobody", before="show", light=("white", 5), act="light_show", wait=6.0, nobody=True)]
    return out, nobody


CALLS, NOBODY = hundred()
assert len(CALLS) == 100
short = [c for c in CALLS if c["kind"] != "hour"]; random.Random(4).shuffle(short)
LAMPS = {f"m{n}": short[n::6] + [NOBODY[n]] for n in range(6)}
LAMPS.update({f"h{n}": [case] for n, case in enumerate(c for c in CALLS if c["kind"] == "hour")})
# One play that is read whole before the hundred, and the same on the build without Light's mend.
LAMPS["pilot"] = [dict(kind="rest", before="quiet", light=("white", 5)),
                  dict(kind="rest", before="answer", light=("white", 5), mark="warm", topic="sea", wait=2.0),
                  dict(kind="speaks", before="speaks", light=("white", 5), mark="warm", topic="moon", wait=5.0),
                  dict(kind="show", before="show", light=("white", 5), act="light_show", wait=6.0),
                  dict(kind="show", before="show", light=("warm", 2), act="light_show_calm", wait=8.0),
                  dict(kind="dark", before="quiet", light=("warm", 1)),
                  NOBODY[0], dict(NOBODY[2], topic="desert")]
# The 17 calls into a light show again, twice each, on Light's head with "one call, one light".
shows = [c for c in CALLS if c["kind"] == "show"]
again = shows + [dict(c, wait=round(random.Random(n).uniform(3, 12), 1)) for n, c in enumerate(shows)]
LAMPS.update({f"s{n}": again[n::6] for n in range(6)})
