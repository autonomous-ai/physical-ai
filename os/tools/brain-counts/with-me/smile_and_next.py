#!/usr/bin/env python3
"""Two things Radio's films showed (8239121160 on #13270, 31 December), counted on a real lamp. No model is asked, and no word of anybody's is printed.

    smile_and_next.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" --bus FILE...
    smile_and_next.py --test

**1. Do they smile?** While somebody is near, `pai-thought` may ask that every ten seconds (`face.rs`), and doesn't where the room shows nothing else than in the picture it last asked of. A mouth is no change of a room, so whoever sits
still and smiles isn't looked at. How often that is the case nothing writes down: it is reckoned here, from when somebody was near (`people[].near` of `world/state`) and when it was asked (the record's `...-face`). A turn is ten seconds
of that time in which it might have been asked and wasn't. Whoever comes near has one at once.
**Bar, set before any run:** skipped in 1 turn of 4 and more: worth a mend. Under twenty turns: no verdict.

**2. How long does what happened wait for its thought?** Somebody arrives, laughs, or something bangs (`world/events`): the time until the next thought that began for an event was asked. A thought for something new waits until the lamp's own
act has its head where it sent it (`waits_to_see`): made for a turn of a second, and a look round holds it for twelve (the PM's `tree-dry`, 31 December). A danger and a pat no longer wait there, these still do.
**Bar, set before any run:** over five seconds in 1 of 10 and more: worth a mend. Under ten: no verdict. *Beside it, in how many of those a look round of the lamp's own was under way (`act/progress`), as only that is this fault's.*

It can't show whether anybody smiled, nor whether a thought begun late was late to them."""
import json
import pathlib
import sys
import tempfile

sys.path[:0] = [str(pathlib.Path(__file__).resolve().parent.parent / name) for name in ("restless", "qwen")]
import real_talk  # noqa: E402
import with_me  # noqa: E402
from what_it_sees import moment_of  # noqa: E402

EVERY, LATE, LATEST, GAP, MINUTE = 10_000, 1_500, 5_000, 30_000, 60_000
HAPPENS = ("arrived", "laughed", "sudden_sound")


def asked(folder, since, until):
    """When it asked how somebody seems, and when a thought was asked: that a minute longer, as what happened at the end of the hour has its thought behind it (dev.sh, 8240783037)."""
    faces, thoughts = [], []
    for row in with_me.rows(folder):
        if row.get("what") != "asked" or not since <= row["at_ms"] < until + MINUTE:
            continue
        if str(row.get("id", "")).endswith("-face"):
            if row["at_ms"] < until:
                faces.append(row["at_ms"])
        elif row.get("by") == "stream" and with_me.of(row, "facts", "round") == 1 and with_me.of(row, "facts", "cause") in ("clock", "change"):
            # Whatever began it, it is told what has happened.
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
    for n, (begin, end) in enumerate(spells):
        # A question a moment late is of this stay, but not one that belongs to the next (Arena, 8240471208).
        after = spells[n + 1][0] if n + 1 < len(spells) else float("inf")
        inside = [at for at in faces if begin <= at < min(end + LATE, after)]
        before = max((at for at in faces if at < begin), default=before)
        due = begin if before is None else max(begin, before + EVERY)
        for at in [*inside, None]:
            until = end if at is None else at
            # Each time it was due, a moment late still being in time, up to the tick (Arena, 8241152042).
            missed = max(0, -((due + LATE - until) // EVERY))
            gap = until - due
            skipped += missed
            might += missed + (at is not None)
            longest = max(longest, gap / 1_000)
            if at is not None:
                due = at + EVERY
    return might, skipped, longest


def waited(happened, thoughts, rounds, known):
    """[(ms until its thought, whether a look round was under way)] of each thing that happened; None where none began within a minute. Two within a second are one: they have one thought.
    Left out where nobody knows: none was seen, and the record ends at `known`, before the five seconds were over."""
    out, last = [], None
    for at in sorted(happened):
        if last is not None and at - last < 1_000:
            continue
        last = at
        first = next((one for one in thoughts if at <= one <= at + MINUTE), None)
        if first is None and known - at < LATEST:
            continue
        out.append((None if first is None else first - at, any(begin < (first or at + MINUTE) and end > at for begin, end in rounds)))
    return out


def look_rounds(told):
    """[(from, to)] of each look round, by `act/progress`; one without an end is taken for fifteen seconds."""
    out, begun = [], {}
    for at, one in told:
        if "scanning" not in str(one.get("what")):
            continue
        if one.get("status") == "started":
            begun.setdefault(one.get("id"), at)
        elif one.get("id") in begun and one.get("status") not in ("waits", "started"):
            out.append((begun.pop(one["id"]), at))
    return out + [(at, at + 15_000) for at in begun.values()]


def tell(worlds, faces, thoughts, happened, rounds, known, until):
    if not worlds:
        return "NOT COUNTED: no `world/state` in that time"
    spells = near(worlds, until)
    might, skipped, longest = turns(spells, faces)
    print(f"1. somebody near for {sum(end - begin for begin, end in spells) / 60_000:.1f} min; asked {len(faces)} times; turns {might}, skipped {skipped}, {100 * skipped / max(1, might):.0f} of 100; the longest time without {longest:.0f} s")
    verdict = "no verdict, under twenty turns" if might < 20 else "WORTH A MEND" if 4 * skipped >= might else "not worth one"
    print(f"   **{verdict}**")
    each = waited(happened, thoughts, rounds, known)
    late = sorted(one for one, _ in each if one is not None)
    over = [(one, under) for one, under in each if one is None or one > LATEST]
    held = "no verdict, under ten" if len(each) < 10 else "WORTH A MEND" if 10 * len(over) >= len(each) else "not worth one"
    middle = f"{late[len(late) // 2] / 1_000:.1f} s in the middle, {late[-1] / 1_000:.1f} the longest" if late else "none had a thought"
    print(f"2. things that happened {len(each)}; {middle}; over {LATEST // 1_000} s or none within a minute {len(over)}, of these with a look round under way {sum(under for _, under in over)}\n   **{held}**")
    return verdict, might, skipped, held, len(each), len(over)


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
    # Away for a second: one question is one stay's (Arena's table).
    for last, asks, right in ((191, range(5), (19, 5)), (201, range(5), (20, 5)), (201, (), (20, 0))):
        spells = [(0, 10_000), (11_000, last * 1_000)]
        times = [0, *(at * 1_000 for n, at in enumerate(range(11, last, 10)) if n not in {17 - k for k in asks})]
        assert turns(spells, times)[:2] == right, (last, asks, turns(spells, times))
    far = 10**9
    for late, right in ((1_499, (4, 4)), (1_500, (4, 4)), (1_501, (5, 5))):
        # Due at 10 s, or missed there and due at 20.
        assert tuple(turns([(0, 190_000)], [0, *(first + late + 10_000 * n for n in range(14))])[1] for first in (10_000, 20_000)) == right, late
    assert waited([0, 500, 100_000, 200_000, 300_000], [800, 112_000, 201_000], [(99_000, 111_000)], far) == [(800, False), (12_000, True), (1_000, False), (None, False)]
    # A look round behind the minute held nothing, whether a thought came at last or not; and where the record ends too soon nobody knows.
    assert waited([0], [90_000], [(70_000, 80_000)], far) == waited([0], [], [(70_000, 80_000)], far) == [(None, False)]
    assert waited([0], [], [], 4_999) == [] and waited([0], [], [], 5_000) == [(None, False)] and waited([0], [2_000], [], 2_000) == [(2_000, False)]
    assert look_rounds([(0, {"id": "a-1", "what": "scanning", "status": "waits"}), (1, {"id": "a-1", "what": "scanning", "status": "started"}), (2, {"id": "a-2", "what": "nod", "status": "started"}), (9, {"id": "a-1", "what": "scanning", "status": "did"})]) == [(1, 9)]
    base = 1_800_000_000_000
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"by": "stream", "id": "run-1-face", "what": "asked", "at_ms": base, "facts": {"round": 1, "cause": "face"}}, {"by": "stream", "id": "run-2", "what": "asked", "at_ms": base + 3_000, "facts": {"round": 1, "cause": "change"}},
                {"by": "stream", "id": "run-3", "what": "asked", "at_ms": base + 4_000, "facts": {"round": 1, "cause": "skills"}}, {"by": "stream", "id": "run-4-face", "what": "asked", "at_ms": base + 900_000, "facts": {"round": 1}}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)))
        assert asked(folder, base, base + 600_000) == ([base], [base + 3_000])
        bus = pathlib.Path(folder, "bus.jsonl")
        its = [("world/state", at, one) for at, one in still] + [("world/events", 1_000 + 60_000 * n, {"kind": "arrived"}) for n in range(9)] + [("world/events", 2_500, {"kind": "said"}), ("world/events", 580_000, {"kind": "laughed"})]
        bus.write_text("\n".join(json.dumps({"t": topic, "at": base + at, "b": one}) for topic, at, one in its))
        # `laughed` stands 20 s before the end of the hour, and nothing is known behind it.
        assert tell(*read(folder, [str(bus)], base, base + 600_000)) == ("WORTH A MEND", 60, 59, "WORTH A MEND", 10, 9)
        # One second before the end, its thought one second behind it: in time, by the same recording.
        late = [{**rows[1], "id": f"run-{n + 10}", "at_ms": base + 1_100 + 60_000 * n} for n in range(9)] + [{**rows[1], "id": "run-30", "at_ms": base + 601_000}]
        pathlib.Path(folder, "day.1.jsonl").write_text("\n".join(map(json.dumps, late)))
        its = [("world/state", at, one) for at, one in [*still, (640_000, world(1))]] + [("world/events", 1_000 + 60_000 * n, {"kind": "arrived"}) for n in range(9)] + [("world/events", 599_000, {"kind": "arrived"}), ("world/events", 600_000, {"kind": "arrived"})]
        bus.write_text("\n".join(json.dumps({"t": topic, "at": base + at, "b": one}) for topic, at, one in its))
        assert tell(*read(folder, [str(bus)], base, base + 600_000))[3:] == ("not worth one", 10, 0)
    print("test: green")


def read(folder, files, since, until):
    real_talk.WANTED = ("world/state", "world/events", "act/progress")
    rows = sorted(((at, topic, body) for name in files for at, topic, body in real_talk.rows(name) if since <= at < until + MINUTE), key=lambda one: one[0])
    of = lambda topic, end=until: [(at, body) for at, one, body in rows if one == topic and at < end]  # noqa: E731
    happened = [at for at, one in of("world/events") if one.get("kind") in HAPPENS]
    known = rows[-1][0] if rows else since
    return of("world/state"), *asked(folder, since, until), happened, look_rounds(of("act/progress", until + MINUTE)), known, until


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
