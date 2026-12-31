#!/usr/bin/env python3
"""Does the lamp's own light set off looks before their time? `pai-thought` looks at once where half of a place is another picture. In a low light the ring breathes, and drawn on a Mac a still room was looked at 20
times a minute by that alone (Reviewer 6 on #13331, 31 December). So a condition keeps it from looking at once while its light moves or is another than at the last look, and with it a flame is missed for which
the lamp turned its light up (Radio, 8246142109). Whether the ring changes half of a *real* picture nobody has shown. A lamp that runs without that condition (`f2072957ee`) shows it: are there more early looks while its light moves?
From the day's record (when each look was asked) and the bus's (`world/state`: the ring, and who is there). No model is asked, no picture is needed. It prints counts: no word, name, place or time of day.

    python3 -B -I early_by_its_light.py --day-record FOLDER [--from "YYYY-MM-DD HH:MM"] [--to "YYYY-MM-DD HH:MM"] FILE...     FOLDER: `day.*.jsonl`, FILE: the bus's, each packed or not
    python3 -B -I early_by_its_light.py --test

*Early*: asked less than 9.5 s behind the look before it, beside an older picture of its place, and not for a face that turned to it (`turned`). A question asked once more of the same newest picture is no look.
*Kept back*: a second in which the condition would have held it: the ring moves (`ring_moves.py`), or its light or the sign over it is another than as the last look was asked. All else is *free*.
A state stands till the next one, five seconds at the most. One in which the eyes don't look (`seen` has no `light`) says too little: who is blind has no early looks, and that isn't the ring's doing. *Nobody there*: the world has nobody in view and nobody here in every state from ten seconds before.

**Bars, before any run,** over the time with nobody there, five minutes kept back at least: early looks in it, a minute: at most 1 more than in the free time: by such a light the ring doesn't set it off, and the condition
only costs flames · 3 more and above: it does, and the condition is needed · between: the look itself should say (`the-look-knows-its-light`).
What it can't tell: how light the room was; so it speaks for that hour's light alone. With people there an early look may be for them, so that row has no bar."""
import argparse, bisect, collections, datetime, json, pathlib, sys  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from ring_moves import WORLD, ZONE, states, why_it_moves  # noqa: E402
from three_models import opened  # noqa: E402

EARLY_MS, STANDS_MS, BEFORE_MS, LEAST_S = 9_500, 5_000, 10_000, 300


def looks(folder):
    """[(ms it was asked, whether it can be an early one)], in order, and how many lines couldn't be read."""
    out, bad = {}, 0
    for path in sorted(pathlib.Path(folder).glob("day.*.jsonl*")):
        with opened(path) as lines:
            try:
                for line in lines:
                    if '-look"' not in line or '"asked"' not in line:
                        continue
                    try:
                        row = json.loads(line)
                    except ValueError:
                        bad += 1
                        continue
                    facts = row.get("facts") or {}
                    if str(row.get("id") or "").endswith("-look") and row.get("what") == "asked":
                        out.setdefault((row.get("by"), row["id"]), (row["at_ms"], facts.get("pictures") or [], facts.get("new")))
            except (EOFError, OSError):
                bad += 1
    told, newest = [], None
    for ms, pictures, new in sorted(out.values(), key=lambda one: one[0]):
        if pictures and pictures[-1] == newest:
            continue  # The same newest picture once more, beside another older one.
        newest = pictures[-1] if pictures else None
        told.append((ms, len(pictures) == 2 and new == "another"))
    return told, bad


def room(rows):
    """[(ms, whether somebody is there or None, what the light is or None, whether it moves)]"""
    out = []
    for ms, topic, body in rows:
        if topic != WORLD:
            continue
        lamp, here = body.get("self") or {}, (body.get("here") or {}).get("someone")
        looks_now = isinstance((body.get("seen") or {}).get("light"), dict)
        there = None if not looks_now else True if body.get("people") or here or body.get("people_in_view") else None if here is None else False
        moves, light, sign = why_it_moves(lamp), lamp.get("light") or {}, lamp.get("sign") or {}
        is_ = None if moves is False else (light.get("on"), light.get("colour"), light.get("level"), sign.get("what"))
        out.append((ms, there, is_, moves not in (None, False)))
    return sorted(out, key=lambda one: one[0])


def count(asked, told, begin=0, end=float("inf")):
    """{(somebody there, kept back): [seconds, early looks]}; what the world says too little of stands under None."""
    out, at, times = collections.defaultdict(lambda: [0, 0]), [one[0] for one in told], [ms for ms, _ in asked]

    def light_at(ms):
        n = bisect.bisect_right(at, ms) - 1
        return told[n][2] if n >= 0 and ms - at[n] <= STANDS_MS else None

    def key(ms):
        n = bisect.bisect_right(at, ms) - 1
        if n < 0 or ms - at[n] > STANDS_MS or told[n][2] is None:
            return None
        near = [one[1] for one in told[bisect.bisect_left(at, ms - BEFORE_MS):n + 1]]
        if True not in near and None in near:
            return None
        last = bisect.bisect_left(times, ms) - 1
        had = light_at(times[last]) if last >= 0 else None
        return True in near, told[n][3] or had is not None and had != told[n][2]
    for n, (ms, *_) in enumerate(told):
        if begin <= ms < end:
            until = told[n + 1][0] if n + 1 < len(told) else ms
            out[key(ms)][0] += min(until - ms, STANDS_MS) / 1_000
    for (before, _), (ms, may) in zip(asked, asked[1:]):
        if may and ms - before < EARLY_MS and begin <= ms < end:
            out[key(ms)][1] += 1
    return dict(out)


def report(found, looks_=0, bad=0):
    rate = lambda s, n: n / s * 60 if s else 0  # noqa: E731
    print(f"{looks_} looks in all · {found.get(None, [0])[0] / 60:.0f} min and {found.get(None, [0, 0])[1]} early looks of which the world says too little · {bad} lines not read")
    print("| | its own light | minutes | early looks | a minute |\n|---|---|---:|---:|---:|")
    for there in (False, True):
        for kept in (True, False):
            s, n = found.get((there, kept), (0, 0))
            print(f"| {'somebody there' if there else 'nobody there'} | {'moves, or is another' if kept else 'as it was, and stands'} | {s / 60:.1f} | {n} | {rate(s, n):.1f} |")
    (s, n), (free_s, free_n) = found.get((False, True), (0, 0)), found.get((False, False), (0, 0))
    more = rate(s, n) - rate(free_s, free_n)
    word = ("no verdict: under five minutes of one of the two" if min(s, free_s) < LEAST_S else "its light doesn't set it off: the condition only costs flames" if more <= 1
            else "its light does: the condition is needed" if more >= 3 else "between: the look itself should say")
    print(f"nobody there: {more:+.1f} early looks a minute while its light moves or is another · **{word}**")
    return word


def test():
    import tempfile
    light = {"on": True, "level": 2, "colour": "warm", "whose": "person"}
    world = lambda moves, someone=False, level=2: {"self": {"light": light | {"level": level} | ({"whose": "mood"} if moves else {})}, "here": {"someone": someone}, "people": [], "seen": {"light": {"dark": False}}}  # noqa: E731
    # Ten minutes in which it breathes, ten in which it stands.
    told = room([(s * 1_000, WORLD, world(s < 600)) for s in range(1_200)])
    every = lambda gap, since, until: [(s * 1_000, True) for s in range(since, until, gap)]  # noqa: E731
    found = count(every(10, 0, 600) + every(10, 600, 1_200), told)
    assert found[False, True][1] == found[False, False][1] == 0 and abs(found[False, True][0] - 600) <= 11, found
    assert "only costs flames" in report(found)
    found = count(every(4, 0, 600) + every(10, 600, 1_200), told)
    assert found[False, True][1] == 149 and "is needed" in report(found), found
    assert "only costs flames" in report(count(every(4, 0, 1_200), told)), "as many early ones while it stands: not by its light"
    assert "between" in report(count(sorted(every(10, 0, 600) + every(60, 4, 600)) + every(10, 600, 1_200), told))
    assert "no verdict" in report(count(every(4, 0, 200), told[:200])) and "no verdict" in report(count([], []))
    # Turned up and standing: another than at the last look, till the next one was asked in it.
    up = room([(s * 1_000, WORLD, world(False, level=2 if s < 100 else 5)) for s in range(200)])
    found = count([(95_000, True), (104_000, True), (108_000, True)], up)
    assert found[False, True] == [5, 1] and found[False, False][1] == 1, found
    # Who left five seconds before is there still, and what the world doesn't say stands apart.
    left = room([(s * 1_000, WORLD, world(False, s < 15)) for s in range(60)])
    assert count([(16_000, True), (20_000, True), (40_000, True), (44_000, True)], left)[True, False][1] == 1
    assert count([(0, True), (4_000, True)], [])[None] == [0, 1] and room([(1, WORLD, {"self": {}})])[0][2] is None
    # A shut eye looks at nothing early, whatever the ring does.
    blind = room([(s * 1_000, WORLD, world(s < 600) | {"seen": {}}) for s in range(1_200)])
    assert count([], blind).keys() == {None} and "no verdict" in report(count([], blind))
    with tempfile.TemporaryDirectory() as folder:
        row = lambda name, at, pictures, new="another", what="asked": json.dumps({"by": "stream", "id": name, "what": what, "at_ms": at, "facts": {"pictures": pictures, "new": new}})  # noqa: E731
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join([row("a-look", 5, [1]), row("b-look", 9, [1, 2]), row("c-look", 11, [0, 2]), row("d-look", 15, [2, 3], "turned"), row("e-look", 19, [2, 4], "never seen"),
                                                                    row("f-face", 20, [2, 5]), row("b-look", 10, [], None, "answered"), '{"what": "asked", "id": "g-look", "at']))
        assert looks(folder) == ([(5, False), (9, True), (15, False), (19, False)], 1), looks(folder)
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
    begin, end = at(ask.begin, 0), at(ask.end, float("inf"))
    asked, bad = looks(ask.day_record)
    told = sorted((one for name in ask.files for one in room(row for row in states(name) if row[0] is not None)), key=lambda one: one[0])
    report(count(asked, told, begin, end), sum(begin <= ms < end for ms, _ in asked), bad)


if __name__ == "__main__":
    main()
