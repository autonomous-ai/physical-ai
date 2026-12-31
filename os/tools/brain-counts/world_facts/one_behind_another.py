#!/usr/bin/env python3
"""Somebody goes, and within a minute somebody else stands there. The world says no `arrived`, as somebody is still here for it; it takes the new face for the one before, and says `face_came` once the eyes tell it that this is somebody else. How often is that, and how late?

    one_behind_another.py --day YYYY-MM-DD --from HH:MM --to HH:MM BUS...
    one_behind_another.py --test

A case: one near face alone in view under a new passing id, less than STAY behind the last look with another one, and nobody in view in between. By what the eyes said of it while it was there (`again`: it's one from before; `unlike`: it's plainly not):
somebody else · the same one · they never said. **And of those who were somebody else: whether the world told a `face_came` for them, and how many seconds behind their first look; and where it didn't, why that may be:** the first of these that is so.
- gone within HELD of the eyes' word: a face's change is told once it has held half a second
- an `arrived` told them: there nobody was here any more
- told under another's track: the eyes knew them for somebody from earlier
- none of these: the world had the word and time enough, and said nothing. *That would be its fault* **And of those who were the same one: how many seconds till the eyes said so (`again`), and of how many they had said first that it's somebody else than one from before (`unlike`):** for that long whoever goes by `unlike` alone takes them for new.
Each `face_came` with no `arrived` beside it is counted as well,
by the hour: that's what it would cost, did each of them begin a thought. Reads `humans/faces/tracked`, `world/events`. Numbers alone, no ids, no clock times: prints are public. Who they really were no script can say.
"""
import argparse, datetime, glob, heapq, re, sys

import what_arrived
from looked_there import ICT, middle

STAY, NEAR, BESIDE, HELD = 60_000, 0.10, 3_000, 700  # ms: `STAY_US`; `SOMEONE_TALL`; an `arrived` told with it; `HELD_US` and a look


def count(rows, start, end):
    looks, told = [], []
    for at, topic, body in rows:
        if not start - STAY <= at <= end + STAY:
            continue
        if topic == "humans/faces/tracked":
            near = {one["id"] for one in body.get("faces") or [] if one["ymax"] - one["ymin"] >= NEAR}
            looks.append((at - (body.get("age_ms") or 0), near, body.get("again") or {}, body.get("unlike") or {}))
        elif topic == "world/events" and body.get("kind") in ("arrived", "face_came"):
            told.append((at, body["kind"], body.get("ref")))
    if not looks:
        sys.exit("NOTHING READ: no humans/faces/tracked in that stretch")
    looks.sort(key=lambda look: look[0])
    arrived = [at for at, kind, _ in told if kind == "arrived"]
    came = [(at, ref) for at, kind, ref in told if kind == "face_came" and start <= at <= end]
    beside = [one for one in came if not any(abs(one[0] - at) <= BESIDE for at in arrived)]
    cases, seen, last = [], set(), None  # last: (when, whom) of the last look with a near face
    for at, near, _, _ in looks:
        new = near - seen
        if last and len(near) == 1 and new and len(last[1]) == 1 and 0 < at - last[0] < STAY and start <= at <= end:
            cases.append((at, next(iter(new)), next(iter(last[1]))))
        seen |= near
        if near:
            last = at, near
    sums = {"somebody else": 0, "the same one": 0, "the eyes never said": 0}
    late, why = [], {"gone within half a second of the eyes' word": 0, "an `arrived` told them": 0, "told under another's track": 0, "**none of these**": 0}
    known, first_unlike = [], []
    for at, name, before in cases:
        its = [look for look in looks if at <= look[0] <= at + STAY and name in look[1]]
        kind = "the same one" if any(name in again for _, _, again, _ in its) else "somebody else" if any(before in (unlike.get(name) or []) for *_, unlike in its) else "the eyes never said"
        sums[kind] += 1
        if kind == "the same one":
            again = next(look[0] for look in its if name in look[2])
            known.append((again - at) / 1000)
            first_unlike += [(again - look[0]) / 1000 for look in its if look[0] < again and look[3].get(name)][:1]
        if kind == "somebody else":
            coming = next((when for when, ref in came if ref == name and when >= at), None)
            if coming is not None:
                late.append((coming - at) / 1000)
                continue
            said = next(look[0] for look in its if before in (look[3].get(name) or []))
            why["gone within half a second of the eyes' word" if its[-1][0] - said < HELD else "an `arrived` told them" if any(at - BESIDE <= when <= its[-1][0] + BESIDE for when in arrived)
                else "told under another's track" if any(at <= when <= its[-1][0] + BESIDE for when, _ in came) else "**none of these**"] += 1
    hours = (end - start) / 3_600_000
    return "\n".join([
        "| a new face alone, less than a minute behind another one | |", "|---|---:|", *(f"| {kind} | {many} |" for kind, many in sums.items()),
        f"| **somebody else, and the world told their coming** | **{len(late)} of {sums['somebody else']}** |",
        f"| how long behind their first look, s | {f'{middle(late):.1f} in the middle, {max(late):.1f} at most' if late else '–'} |",
        *(f"| not told: {kind} | {many} |" for kind, many in why.items()),
        f"| the same one: known again after, s | {f'{middle(known):.1f} in the middle, {max(known):.1f} at most' if known else '–'} |",
        f"| known again only after more than 5 s | {sum(late > 5 for late in known)} of {len(known)} |",
        f"| **told from somebody first, and known again only then** | **{len(first_unlike)} of {len(known)}** |",
        f"| for how long, s | {f'{middle(first_unlike):.1f} in the middle, {max(first_unlike):.1f} at most' if first_unlike else '–'} |", "",
        f"`face_came` with no `arrived` beside it: {len(beside)}, {len(beside) / hours:.0f} an hour; `arrived`: {sum(start <= at <= end for at in arrived)}"])


def test():
    t0 = 1_798_600_000_000
    rows = []

    def there(first, last, name, word=None, told_at=None, tall=0.3):
        for n in range(int((last - first) * 4)):
            s = first + n / 4
            body = {"age_ms": 0, "faces": [{"id": name, "ymin": 0.1, "ymax": 0.1 + tall}]}
            if word and s >= first + 2:
                body.update(word)
            rows.append((t0 + int(s * 1000), "humans/faces/tracked", body))
        if told_at:
            rows.append((t0 + int(told_at * 1000), "world/events", {"kind": "face_came", "ref": name}))

    there(10, 20, "a", told_at=10.5)
    rows.append((t0 + 10_500, "world/events", {"kind": "arrived"}))
    there(26, 36, "b", {"unlike": {"b": ["a"]}}, told_at=28.5)
    there(40, 50, "c", {"again": {"c": "b"}})
    there(55, 65, "d")
    there(68, 78, "e", {"unlike": {"e": ["d"]}})
    there(81, 83.5, "h", {"unlike": {"h": ["e"]}})
    # The same one again, and for the first of its seconds only told from another.
    there(86, 90, "i", {"unlike": {"i": ["a"]}})
    there(90, 96, "i", {"again": {"i": "h"}, "unlike": {"i": ["a"]}})
    # More than a minute behind, and across the room: no case.
    there(160, 170, "f", told_at=160.5)
    there(180, 190, "g", tall=0.05)
    told = count(sorted(rows, key=lambda row: row[0]), t0, t0 + 3_600_000)
    assert "| somebody else | 3 |" in told and "| the same one | 2 |" in told and "**1 of 2** |" in told and "known again only after more than 5 s | 1 of 2" in told and "| for how long, s | 4.0 in the middle, 4.0 at most |" in told and "| the eyes never said | 1 |" in told, told
    assert "| **somebody else, and the world told their coming** | **1 of 3** |" in told and "eyes' word | 1 |" in told and "**none of these** | 1 |" in told and "| 2.5 in the middle, 2.5 at most |" in told, told
    assert "with no `arrived` beside it: 2, 2 an hour; `arrived`: 1" in told and not re.search(r"\d\d:\d\d", told), told
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    if not (args.files and args.day_ and args.from_ and args.to_):
        parser.error("FILE, --day, --from and --to, please")
    start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    paths = sorted(path for given in args.files for path in (glob.glob(given) or [given]))
    print(count(heapq.merge(*map(what_arrived.lines, paths), key=lambda row: row[0]), start, end))


if __name__ == "__main__":
    main()
