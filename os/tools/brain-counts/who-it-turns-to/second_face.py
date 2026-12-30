#!/usr/bin/env python3
"""The eyes read where somebody looks for the largest face alone. How often is there a second one large enough to be read, and how much of what turns the head comes from it? (#13196, 30 Dec.)

    second_face.py --day 2026-12-30 --from 14:40 --to 15:35 BUS...      topics: humans/faces/tracked attention/focus world/state
    second_face.py --test

For whoever isn't the largest face, "looks at the lamp" goes by the head alone (60 degrees), as for a face never read. Reading a second one costs a cut and one more run of the mesh, and pai-npu gives the gaze one run every 200 ms: so either both take turns, each read half as often, or that budget grows.
- *large enough*: at least `READ` of the picture wide. The mesh wants the eyes 16 px apart in a picture 1,280 wide, and they are some 0.42 of a face's box apart: **reckoned, not read**
- *the second*: the next largest face of a look, by its height, as the eyes choose the largest
- the focus names a face by the world's track and a look by its passing id (Light on #13196, 30 Dec, 15:46): `world/state` says which is whose
- a *glance* is Light's (`glances.py`), here by whether the face was the largest one as it began
**Bar, set before the run,** over a hundred glances at least and `LONG` minutes with two faces large enough: a third or more of the glances are of a face that isn't the largest and is large enough: **the second face is worth its cost.** A tenth or fewer: it isn't, and "too late" comes first. Between: said and no more.
What it can't say: whether a glance was meant, and what the second reading costs on a lamp."""
import argparse, bisect, collections, datetime, sys  # noqa: E401

import glances as gl
import one_thing as ot

READ, LONG, STEP = 0.030, 10, 1_000
TWO = ("nobody", "one face", "two and more, none but the largest large enough", "two and more, a second one large enough")


def order(faces):
    """The faces of a look, the largest first."""
    return sorted(faces, key=lambda one: one["ymax"] - one["ymin"], reverse=True)


def readable(face):
    return face["xmax"] - face["xmin"] >= READ


def count(rows):
    did, minutes, looks, at_before = collections.Counter(), collections.Counter(), [], None
    for at, topic, body in rows:
        if topic != gl.FACES:
            continue
        faces = order(body.get("faces") or [])
        kind = TWO[0] if not faces else TWO[1] if len(faces) == 1 else TWO[3] if readable(faces[1]) else TWO[2]
        minutes[kind] += min(at - at_before, STEP) / 60_000 if at_before is not None else 0
        at_before = at
        looks.append((at, {one["id"]: ("largest" if n == 0 else "another, large enough" if readable(one) else "another, too small") for n, one in enumerate(faces)}))
        for n, one in enumerate(faces):
            which = "largest" if n == 0 else "another, large enough" if readable(one) else "another, too small"
            way, says = gl.by(one)
            did["looks", which, f"by the {way}, {'yes' if says else 'no'}" if way else "nothing told"] += 1
    whose = dict(looks)
    found = gl.glances(rows)
    for one in found:
        did["glances", whose[one["from"]][one["id"]]] += 1
    last, times, track = None, sorted(whose), {}
    for at, topic, body in rows:
        if topic == gl.WORLD:
            track.update((name, one["track"]) for one in body.get("people") or [] for name in one.get("ids") or [] if one.get("track"))
        if topic != gl.FOCUS:
            continue
        now = (body.get("track"), body.get("why"))
        if now != last and now[1] == "facing":
            near = (which for then in reversed(times[:bisect.bisect_right(times, at)][-8:]) for name, which in whose[then].items() if now[0] in (name, track.get(name)))
            seen = next(near, "a face of no look near")
            did["turned to", seen] += 1
        last = now
    return did, minutes, len(found)


def verdict(did, minutes, glances):
    if glances < 100 or minutes[TWO[3]] < LONG:
        return "too few to say"
    second = did["glances", "another, large enough"]
    return "**the second face is worth its cost**" if second * 3 >= glances else "**it isn't**, too late comes first" if second * 10 <= glances else "between: said and no more"


def show(did, minutes, glances, hours):
    print("| in view | minutes |\n|---|---:|")
    for kind in TWO:
        print(f"| {kind} | {minutes[kind]:.1f} |")
    ways = ("by the eyes, yes", "by the eyes, no", "by the head, yes", "by the head, no", "nothing told")
    print("\n| looks at | " + " | ".join(ways) + " | glances, an hour | the lamp turned to them for it, an hour |\n|---|" + "---:|" * (len(ways) + 2))
    for which in ("largest", "another, large enough", "another, too small"):
        print(f"| {'the largest face' if which == 'largest' else which} | " + " | ".join(str(did["looks", which, way]) for way in ways) + f" | {did['glances', which] / hours:.0f} | {did['turned to', which] / hours:.0f} |")
    print(f"\n- turned to a face of no look near: {did['turned to', 'a face of no look near']}\n- {glances} glances, {did['glances', 'another, large enough']} of them by another face, large enough: {verdict(did, minutes, glances)}")


def test():
    def rows(people, looks=1_200):
        out = []
        for n in range(looks):
            faces = [{"id": name, "xmin": x - wide / 2, "xmax": x + wide / 2, "ymin": 0.3, "ymax": 0.3 + wide * 1.6, "facing": facing(n), **({"looking": looking(n)} if looking and looking(n) is not None else {})} for name, x, wide, facing, looking in people]
            out.append((n * 500, gl.FACES, {"faces": faces}))
        return out
    often = lambda n: n % 6 > 2  # noqa: E731
    never, always = lambda n: False, lambda n: True
    big, second, small = ("a", 0.3, 0.12, always, never), ("b", 0.7, 0.08, often, None), ("b", 0.7, 0.02, often, None)
    did, minutes, glances = count(rows([big, second]))
    assert glances == 200 and did["glances", "another, large enough"] == 200 and abs(minutes[TWO[3]] - 10) < 0.1, (did, minutes)
    assert did["looks", "largest", "by the eyes, no"] == 1_200 and did["looks", "another, large enough", "by the head, yes"] == 600
    longer = count(rows([big, second], 1_400))
    assert "worth" in verdict(*longer), longer
    show(*longer, 0.2)
    # Too small to be read: another reading wouldn't help them.
    did, minutes, glances = count(rows([big, small], 1_400))
    assert did["glances", "another, too small"] == glances > 200 and minutes[TWO[3]] == 0 and verdict(did, minutes, glances) == "too few to say"
    # The largest face's own glances aren't the second's, whichever is named first.
    did, minutes, glances = count(rows([("b", 0.7, 0.08, never, None), ("a", 0.3, 0.12, always, often)], 1_400))
    assert did["glances", "largest"] == glances > 200 and "isn't" in verdict(did, minutes, glances)
    # Whoever's glance it is, is told as it begins: they come nearer in the middle of it.
    nearer = [(at, topic, {"faces": [{**one, "ymax": one["ymax"] + (0.2 if one["id"] == "b" and at >= 2_000 else 0)} for one in body["faces"]]}) for at, topic, body in rows([big, second], 7)]
    did, _, glances = count(nearer)
    assert (glances, did["glances", "another, large enough"], did["glances", "largest"]) == (1, 1, 0), did
    # Alone, or nobody, or a gap in the record.
    did, minutes, glances = count(rows([big], 10) + [(60_000, gl.FACES, {"faces": []})])
    assert minutes[TWO[1]] == 4.5 / 60 and minutes[TWO[0]] == 1 / 60 and minutes[TWO[3]] == 0, minutes
    # A turn counts for whoever it went to, each once, and only one for a look at the lamp.
    faces = rows([big, second], 20)
    turns = [(1_600, gl.FOCUS, {"track": "b", "why": "facing"}), (1_700, gl.FOCUS, {"track": "b", "why": "facing"}), (2_600, gl.FOCUS, {"track": "a", "why": "heard"}), (3_100, gl.FOCUS, {"track": "a", "why": "facing"}), (3_600, gl.FOCUS, {"track": "z", "why": "facing"})]
    did, _, _ = count(sorted(faces + turns, key=lambda one: one[0]))
    assert (did["turned to", "another, large enough"], did["turned to", "largest"], did["turned to", "a face of no look near"]) == (1, 1, 1), did
    # The same, with the focus' faces named by the world's tracks.
    named = [(0, gl.WORLD, {"people": [{"track": "t-1", "ids": ["a"]}, {"track": "t-2", "ids": ["z", "b"]}]})] + [(at, topic, {**body, "track": {"a": "t-1", "b": "t-2"}.get(body["track"], "t-9")}) for at, topic, body in turns]
    did, _, _ = count(sorted(faces + named, key=lambda one: one[0]))
    assert (did["turned to", "another, large enough"], did["turned to", "largest"], did["turned to", "a face of no look near"]) == (1, 1, 1), did
    many = collections.Counter({("glances", "another, large enough"): 34, ("glances", "largest"): 66})
    assert "worth" in verdict(many, {TWO[3]: 10}, 100) and "between" in verdict(many, {TWO[3]: 10}, 103) and "between" in verdict(many, {TWO[3]: 10}, 170) and "isn't" in verdict(many, {TWO[3]: 10}, 340) and verdict(many, {TWO[3]: 9.9}, 100) == verdict(many, {TWO[3]: 10}, 99) == "too few to say"
    print("\ntest: green")


def main():
    if "--test" in sys.argv:
        return test()
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="since", required=True)
    ask.add_argument("--to", required=True)
    ask.add_argument("files", nargs="+")
    args = ask.parse_args()
    since, until = (datetime.datetime.fromisoformat(f"{args.day}T{at}:00").replace(tzinfo=ot.ZONE).timestamp() * 1000 for at in (args.since, args.to))
    rows = ot.need(sorted((one for name in args.files for one in ot.messages(name, (gl.FACES, gl.WORLD)) if since <= one[0] <= until), key=lambda one: one[0]), gl.FACES, gl.FOCUS, gl.WORLD)
    show(*count(rows), (until - since) / 3_600_000)


if __name__ == "__main__":
    main()
