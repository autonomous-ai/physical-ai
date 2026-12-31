#!/usr/bin/env python3
"""Two things Radio's films showed (8239121160 on #13270, 31 December), counted on a real lamp. No model is asked, and no word of anybody's is printed.

    smile_and_next.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" --bus FILE...
    smile_and_next.py --test

**1. Do they smile?** While somebody is near, `pai-thought` may ask that every ten seconds (`face.rs`), and doesn't where the room shows nothing else than in the picture it last asked of. A mouth is no change of a room, so whoever sits
still and smiles isn't looked at. How often that is the case nothing writes down: it is reckoned here, from when somebody was near (`people[].near` of `world/state`) and when it was asked (the record's `...-face`). A turn is ten seconds
of that time in which it might have been asked and wasn't. Whoever comes near has one at once.
**Bar, set before any run:** skipped in 1 turn of 4 and more: worth a mend. Under twenty turns: no verdict.

**2. One behind another.** Somebody goes, and another comes into their place before the world has it empty: neither `arrived` nor more than before. Reckoned as `Stream::another_has_come` does it (`brain-loop/one-behind-another`), from each
`world/state`: how often the eyes said that it's plainly another face, and whether a thought began within five seconds of that word all the same. **No bar: it says how much the mend would be worth.**

It can't show whether anybody smiled, nor who came without the eyes being sure of it."""
import json
import pathlib
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent.parent / name) for name in ("restless", "qwen")]
import real_talk  # noqa: E402
import with_me  # noqa: E402
from what_it_sees import moment_of  # noqa: E402

EVERY, LATE, SOON, GAP = 10_000, 1_500, 5_000, 30_000


def asked(folder, since, until):
    """When it asked how somebody seems, and when a thought was asked."""
    faces, thoughts = [], []
    for row in with_me.rows(folder):
        if row.get("what") != "asked" or not since <= row["at_ms"] < until:
            continue
        if str(row.get("id", "")).endswith("-face"):
            faces.append(row["at_ms"])
        elif row.get("by") == "stream" and with_me.of(row, "facts", "round") == 1 and with_me.of(row, "facts", "cause") in ("clock", "change"):
            thoughts.append(row["at_ms"])
    return sorted(faces), sorted(thoughts)


def near(worlds, until):
    """[(from, to)] in which somebody was near, by the world. A gap in the bus ends one: nobody knows what was in it."""
    out, begun, last = [], None, None
    for at, world in [*worlds, (until, {})]:
        if begun is not None and last is not None and at - last > GAP:
            out.append((begun, last))
            begun = None
        is_near = any(one.get("near") is True for one in world.get("people") or [])
        if is_near and begun is None:
            begun = at
        if not is_near and begun is not None:
            out.append((begun, at))
            begun = None
        last = at
    return out


def turns(spells, faces):
    """(turns in which it might have been asked, of these those in which it wasn't, the longest time without, in s)."""
    might = skipped = longest = 0
    before = None
    for begin, end in spells:
        inside = [at for at in faces if begin <= at < end + LATE]
        before = max((at for at in faces if at < begin), default=before)
        due = begin if before is None else max(begin, before + EVERY)
        for at in [*inside, None]:
            if at is None:
                missed = max(0, (end - due - LATE) // EVERY + 1) if end - due > LATE else 0
                gap = end - due
            else:
                missed = max(0, at - due - LATE) // EVERY + (at - due > LATE)
                gap = at - due
            skipped += missed
            might += missed + (at is not None)
            longest = max(longest, gap / 1_000)
            if at is not None:
                due = at + EVERY
    return might, skipped, longest


def who(world):
    return [(of.get("n"), one.get("person")) for one in world.get("people") or [] for of in [one.get("face") or {}] if of.get("n") is not None or one.get("person")]


def has(these, one):
    return any(any(a is not None and a == b for a, b in zip(other, one)) for other in these)


def another(worlds):
    """When the eyes' word came that somebody plainly another stands in the place of one who has gone, as `Stream::another_has_come` has it."""
    out, last, before = [], [], []
    for at, world in worlds:
        if with_me.of(world, "here", "someone") is False:
            last = before = []
            continue
        now = who(world)
        if not now:
            continue
        if any(not has(now, one) for one in last) and any(not has(last, one) for one in now):
            before = last
        last = now
        told = {(with_me.of(one, "face", "n"), other) for one in with_me.of(world, "happened", "entries") or [] for other in one.get("unlike") or []}
        gone, new = [one for one in before if not has(now, one)], [one for one in now if not has(before, one)]
        if any((a[0], b[0]) in told or (b[0], a[0]) in told for a in new for b in gone):
            out.append(at)
            before = []
    return out


def tell(worlds, faces, thoughts, until):
    if not worlds:
        return "NOT COUNTED: no `world/state` in that time"
    spells = near(worlds, until)
    might, skipped, longest = turns(spells, faces)
    print(f"1. somebody near for {sum(end - begin for begin, end in spells) / 60_000:.1f} min; asked {len(faces)} times; turns {might}, skipped {skipped}, {100 * skipped / max(1, might):.0f} of 100; the longest time without {longest:.0f} s")
    verdict = "no verdict, under twenty turns" if might < 20 else "WORTH A MEND" if 4 * skipped >= might else "not worth one"
    came = another(worlds)
    had = sum(any(at - 1_000 <= one <= at + SOON for one in thoughts) for at in came)
    print(f"   **{verdict}**\n2. plainly another in the place of one who had gone: {len(came)}; a thought within {SOON // 1_000} s of that word: {had}")
    return verdict, might, skipped, len(came), had


def test():
    def world(*faces, here=True, unlike=(), close=True):
        return {"here": {"someone": here}, "people": [{"near": close, "face": {"n": n}} for n in faces], "happened": {"entries": [{"face": {"n": a}, "unlike": [b]} for a, b in unlike]}}
    still = [(at * 1_000, world(1)) for at in range(0, 601)]
    assert turns(near(still, 600_000), [at * 1_000 for at in range(0, 600, 10)])[:2] == (60, 0)
    assert turns(near(still, 600_000), [0])[:2] == (60, 59), turns(near(still, 600_000), [0])
    assert turns(near(still, 600_000), [at * 1_000 for at in range(0, 600, 20)])[:2] == (60, 30)
    assert turns(near(still, 600_000), [])[1] == 60
    assert near([(at, world(1, close=False)) for at, _ in still], 600_000) == []
    # Nobody knows what was in a hole of the bus.
    assert near([(0, world(1)), (10_000, world(1)), (300_000, world(1)), (310_000, world(1))], 311_000) == [(0, 10_000), (300_000, 311_000)]
    steps = [world(1), world(), world(2), world(), world(3), world(3, unlike=[(3, 2)]), world(3, unlike=[(3, 2)]), world(4, unlike=[(3, 2), (4, 3)]), world(4, 5), world(4, 6), world(here=False), world(7, unlike=[(7, 4), (7, 6)])]
    assert another(list(enumerate(steps))) == [5, 7]
    base = 1_800_000_000_000
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"by": "stream", "id": "run-1-face", "what": "asked", "at_ms": base, "facts": {"round": 1, "cause": "face"}}, {"by": "stream", "id": "run-2", "what": "asked", "at_ms": base + 3_000, "facts": {"round": 1, "cause": "change"}},
                {"by": "stream", "id": "run-3", "what": "asked", "at_ms": base + 4_000, "facts": {"round": 1, "cause": "skills"}}, {"by": "stream", "id": "run-4-face", "what": "asked", "at_ms": base + 900_000, "facts": {"round": 1}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert asked(folder, base, base + 600_000) == ([base], [base + 3_000])
        bus = pathlib.Path(folder, "bus.jsonl")
        bus.write_text("\n".join(json.dumps({"t": "world/state", "at": base + at, "b": one}) for at, one in [*still[:300], (300_000, world(2, unlike=[(2, 1)])), *[(at, world(2)) for at, _ in still[301:]]]))
        assert tell(*read(folder, [str(bus)], base, base + 600_000)) == ("WORTH A MEND", 60, 59, 1, 0)
    print("test: green")


def read(folder, files, since, until):
    real_talk.WANTED = ("world/state",)
    worlds = sorted(((at, body) for name in files for at, _, body in real_talk.rows(name) if since <= at < until), key=lambda one: one[0])
    return worlds, *asked(folder, since, until), until


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    elif len(sys.argv) > 1 and "--bus" in sys.argv:
        since, until = (moment_of(sys.argv[sys.argv.index(name) + 1]) for name in ("--from", "--to"))
        found = tell(*read(sys.argv[1], sys.argv[sys.argv.index("--bus") + 1:], since, until))
        if isinstance(found, str):
            sys.exit(found)
    else:
        sys.exit(__doc__)
