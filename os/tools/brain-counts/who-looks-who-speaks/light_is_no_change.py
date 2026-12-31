#!/usr/bin/env python3
"""Does our Qwen call the lamp's own light a change? `pai-thought` would look at once where half of the picture is another, and leave that only once the answer to such a look was "changed: no". That holds only if
a ring that moves, in a room with nobody in it, is no change to the model: else a still room at night would be looked at all night long (Reviewer 6 on #13270, 31 December: 25 looks a minute).
From the day's record (the looks and their answers) and the bus's (`world/state`: the ring, and who is there). No model is asked. It prints counts: no word, name, place or time of day.

    python3 -B -I light_is_no_change.py --day-record FOLDER [--from "YYYY-MM-DD HH:MM"] [--to "YYYY-MM-DD HH:MM"] FILE...     FOLDER: `day.*.jsonl`, FILE: the bus's, each packed or not
    python3 -B -I light_is_no_change.py --test

A *look* here has an older picture of its place beside it and a first answer that says yes or no to "changed". It is only asked where some cell of the picture is another, so each of them is a picture that differs.
*Nobody there*: the world has nobody in view and nobody here in every state from ten seconds before the look to the look. *Moves*: the ring does, as `ring_moves.py` tells it, in one of those states.

It says nothing of how much of the picture was another: that isn't in the record. Those in which half was may be called a change more often.

**Bar, before any run,** of the looks with nobody there while the ring moves, thirty of them at least: "changed: yes" in at most 1 of 10, else it isn't built in.
What this can't tell: whether something had really changed (a door, the dawn). It counts against the bar all the same."""
import argparse, bisect, collections, datetime, json, pathlib, re, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from ring_moves import WORLD, ZONE, states, why_it_moves  # noqa: E402
from three_models import opened  # noqa: E402

BEFORE_MS, LEAST = 10_000, 30
CHANGED = re.compile(r"^\W*changed\W*:\W*(yes|no)\b", re.I | re.M)


def looks(folder):
    """[(ms it was asked, whether it said that something has changed)], how many had no answer to that, and how many lines couldn't be read."""
    asked, out, silent, bad = {}, [], 0, 0
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
        with opened(path) as lines:
            try:
                for line in lines:
                    if '-look"' not in line:
                        continue
                    try:
                        row = json.loads(line)
                    except ValueError:
                        bad += 1
                        continue
                    name, facts = row.get("id") or "", row.get("facts") or {}
                    if not name.endswith("-look"):
                        continue
                    if row.get("what") == "asked" and len(facts.get("pictures") or []) == 2 and name not in asked:
                        asked[name] = row["at_ms"]
                    elif row.get("what") == "answered" and asked.get(name):
                        found = CHANGED.search((row.get("words") or {}).get("text") or "")
                        if found:
                            out.append((asked[name], found[1].lower() == "yes"))
                        silent += not found
                        asked[name] = None
            except (EOFError, OSError):
                bad += 1
    return sorted(out), silent, bad


def room(rows):
    """[(ms, whether somebody is there, whether the ring moves)]; None for what the world doesn't say."""
    out = []
    for ms, topic, body in rows:
        if topic != WORLD:
            continue
        here, moves = (body.get("here") or {}).get("someone"), why_it_moves(body.get("self") or {})
        there = True if body.get("people") or here or body.get("people_in_view") else None if here is None else False
        out.append((ms, there, None if moves is False else moves is not None))
    return sorted(out, key=lambda one: one[0])


def count(asked, told, begin=0, end=float("inf")):
    """{(somebody there, the ring moves): [looks, "changed: yes"]}; a look the world says too little of stands under None."""
    out, at = collections.defaultdict(lambda: [0, 0]), [ms for ms, *_ in told]
    for ms, changed in asked:
        if not begin <= ms < end:
            continue
        some = told[bisect.bisect_left(at, ms - BEFORE_MS):bisect.bisect_right(at, ms)]
        there, moves = [one[1] for one in some], [one[2] for one in some]
        known = some and (True in there or None not in there) and (True in moves or None not in moves)
        key = (True in there, True in moves) if known else None
        out[key][0] += 1
        out[key][1] += changed
    return dict(out)


def report(found, silent=0, bad=0):
    print(f"{sum(n for n, _ in found.values())} looks beside an older picture · {found.get(None, [0])[0]} of them the world says too little of · {silent} without a yes or a no · {bad} lines not read")
    print("| | the ring | looks | \"changed: yes\" |\n|---|---|---:|---:|")
    for there in (False, True):
        for moves in (True, False):
            n, yes = found.get((there, moves), (0, 0))
            print(f"| {'somebody there' if there else 'nobody there'} | {'moves' if moves else 'stands still'} | {n} | {yes}{f' ({100 * yes / n:.0f} %)' if n else ''} |")
    n, yes = found.get((False, True), (0, 0))
    word = f"no verdict: under {LEAST}" if n < LEAST else "HELD" if yes * 10 <= n else "MISSED"
    print(f"nobody there, the ring moves: {yes} of {n} · **{word}**")
    return word


def test():
    import tempfile
    light = {"on": True, "level": 2, "colour": "warm", "whose": "mood"}
    world = lambda moves, someone: {"self": {"light": light | ({} if moves else {"whose": "person"})}, "here": {"someone": someone}, "people": []}  # noqa: E731
    still = [(s * 1_000, WORLD, world(True, False)) for s in range(1_000)]
    asked = [(s * 1_000, s % 100 == 0) for s in range(20, 1_000, 20)]
    assert count(asked, room(still)) == {(False, True): [49, 9]} and report(count(asked, room(still))) == "MISSED"
    assert report(count([(ms, ms == 20_000) for ms, _ in asked], room(still))) == "HELD" and report(count(asked, room(still), 0, 100_000)).startswith("no verdict")
    # Who left five seconds before counts as there; a ring that stands and a world that says nothing are apart.
    left = [(ms, topic, world(True, ms < 15_000)) for ms, topic, _ in still]
    assert count([(20_000, True), (40_000, False)], room(left)) == {(True, True): [1, 1], (False, True): [1, 0]}
    assert count([(20_000, True)], room([(ms, topic, world(False, False)) for ms, topic, _ in still])) == {(False, False): [1, 1]}
    assert count([(20_000, True)], []) == {None: [1, 1]} == count([(20_000, True)], room([(15_000, WORLD, {"self": {"light": light}})])) and room([(1, WORLD, {"people": [{}], "self": {}})]) == [(1, True, None)]
    with tempfile.TemporaryDirectory() as folder:
        row = lambda name, what, at, facts, text=None: json.dumps({"by": "stream", "id": name, "what": what, "at_ms": at, "facts": facts, "words": {"text": text}})  # noqa: E731
        two, one = {"pictures": [1, 2]}, {"pictures": [2]}
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join([
            row("a-look", "asked", 5, two), row("a-look", "answered", 9, {}, "changed: no\nhurt: not at all"),
            row("a-look", "asked", 10, two), row("a-look", "answered", 12, {}, "changed: yes"),      # its second question: the first answer counts
            row("b-look", "asked", 6, one), row("b-look", "answered", 9, {}, "changed: yes"),        # nothing beside it
            row("c-look", "asked", 7, two), row("c-look", "answered", 9, {}, "**Changed:** Yes\nseen: a desk"),
            row("d-look", "asked", 8, two), row("d-look", "answered", 9, {"ended": "failed"}),
            row("e", "asked", 8, two), row("e", "answered", 9, {}, "changed: yes"), '{"id": "f-look", "wh']))
        assert looks(folder) == ([(5, False), (7, True)], 1, 1), looks(folder)
    print("test: all as it should be")


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--day-record")
    ask.add_argument("--from", dest="begin")
    ask.add_argument("--to", dest="end")
    ask.add_argument("--test", action="store_true")
    ask.add_argument("files", nargs="*")
    ask = ask.parse_args()
    if ask.test:
        return test()
    if not ask.files or not ask.day_record:
        raise SystemExit("which records?")
    at = lambda text, other: datetime.datetime.strptime(text, "%Y-%m-%d %H:%M").replace(tzinfo=ZONE).timestamp() * 1_000 if text else other  # noqa: E731
    asked, silent, bad = looks(ask.day_record)
    told = sorted((one for name in ask.files for one in room(states(name))), key=lambda one: one[0])
    report(count(asked, told, at(ask.begin, 0), at(ask.end, float("inf"))), silent, bad)


if __name__ == "__main__":
    main()
