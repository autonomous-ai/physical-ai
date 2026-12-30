#!/usr/bin/env python3
"""The talk is told "What you saw 35 s ago", and the small look has looked there since. How often could it be told as well that nothing had changed, and until when?

    python3 -B looked_since.py --day FOLDER BUS... --from HH:MM[:SS] --to HH:MM[:SS] [--not HH:MM:SS-HH:MM:SS ...]
    python3 -B looked_since.py --test

From the lamp's own record; no model is asked, and no word is printed. For every line the lamp was called with (`call/verdict`, settled, once each): how old `saw` in the newest `world/state` was, and which small looks
had their answer by then, whose newer picture is younger than that and shows the same place, by the joints (`Pose::moved` at most 5 %). Of these, in the order of their pictures:

| | |
|---|---|
| **may be told** | at least one says "changed: no" before any found something: the last such one is the time |
| something was found first | none may be told: a later "the same" is held against a newer picture than the thought's |
| no look there since | the head was elsewhere, or no look had come back |
| can't be placed | the joints of the thought's picture are not in the record |

**Bar, set before any run (Quiet 2 on #13270, 31 Dec 2026, 5:52):** of the lines whose `saw` was over 30 s old, one in four and more may be told: worth the field. Fewer: not. Under twenty such lines: no verdict.
Several lines of one talk count each, as each is an answer; so the talks stand beside them (lines less than a minute apart are one)."""
import argparse, bisect, os, statistics, sys  # noqa: E401

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import night_watch  # noqa: E402
import nobody  # noqa: E402
import shift_and_find  # noqa: E402

VERDICT = "call/verdict"
nobody.WANTED += (VERDICT,)
SAME_PLACE, OLD_S, FEW, STALE_S = 0.05, 30, 20, 15
KINDS = ("may be told", "something was found first", "no look there since", "can't be placed")


def looks_of(rows):
    """[(newer picture us, answered at, whether it says that nothing changed)] of the whole small looks, and [(at, wall less lamp clock)]."""
    asked, out, clocks = {}, [], []
    for row in rows:
        name, at = row.get("id"), row["at_ms"] / 1000
        if isinstance(row.get("at_us"), int):
            clocks.append((at, at - row["at_us"] / 1e6))
        facts = row.get("facts") or {}
        if row.get("what") == "asked" and facts.get("cause") == "look" and facts.get("round") in (1, None) and facts.get("pictures"):
            asked[name] = facts["pictures"]
        elif row.get("what") == "answered" and name in asked and facts.get("ended") == "whole":
            text = night_watch.of(row, "words", "text") or ""
            said = {found[1].lower(): found[2] for found in map(night_watch.SAID.match, text.splitlines()) if found}
            pictures = asked.pop(name)
            # Alone it has nothing to be the same as; what it wrote down counts as found.
            out.append((max(pictures), at, len(pictures) > 1 and said.get("changed", "").lower().startswith("no")))
    return sorted(out), sorted(clocks)


def wall(clocks, at_us, near):
    """When that was, by the wall, with the two clocks held against each other nearest to `near`."""
    n = bisect.bisect_left(clocks, (near,))
    return at_us / 1e6 + min(clocks[max(0, n - 1):n + 1], key=lambda one: abs(one[0] - near))[1]


def judged(lines, looks, clocks, times, poses):
    """[(when, how old `saw` was, which of `KINDS`, how old the look was that may be told)]"""
    out = []
    for at, saw_us in lines:
        saw = wall(clocks, saw_us, at)
        was = shift_and_find.pose_at(times, poses, saw)
        kind, told = (KINDS[2], None) if was else (KINDS[3], None)
        for newer_us, answered, same in looks if was else ():
            if newer_us <= saw_us or answered > at:
                continue
            newer = wall(clocks, newer_us, answered)
            now = shift_and_find.pose_at(times, poses, newer) if newer < at else None
            if now is None or shift_and_find.moved(was, now)[0] > SAME_PLACE:
                continue
            if not same:
                kind, told = KINDS[1], None
                break
            kind, told = KINDS[0], at - newer
        out.append((at, at - saw, kind, told))
    return out


def show(found, none):
    old = [one for one in found if one[1] > OLD_S]
    print(f"{len(found)} lines it was called with and had seen something before; {none} more when it had seen nothing")
    if not found:
        return "NO RESULT"
    print(f"`saw` was {statistics.median(one[1] for one in found):.0f} s old in the middle; over {OLD_S} s in {len(old)}, in {sum(b - a > 60 for a, b in zip([-1e9, *(one[0] for one in old)], [one[0] for one in old]))} talks")
    print(f"\n| | all lines | `saw` over {OLD_S} s old |\n|---|---:|---:|")
    for kind in KINDS:
        print(f"| {kind} | {sum(one[2] == kind for one in found)} | {sum(one[2] == kind for one in old)} |")
    told = [one for one in old if one[2] == KINDS[0]]
    if told:
        print(f"\nOf the {len(told)}: `saw` {statistics.median(one[1] for one in told):.0f} s old in the middle, the last look there {statistics.median(one[3] for one in told):.0f} s; at most 15 s in {sum(one[3] <= 15 for one in told)}")
    held = "no verdict, too few" if len(old) < FEW else "WORTH THE FIELD" if len(told) * 4 >= len(old) else "NOT WORTH IT"
    print(f"\n**{len(told)} of {len(old)}: {held}**")
    return held


def read(files, inside):
    lines, none, lost, joints, had, state, seen = [], 0, 0, [], None, None, set()
    rows = sorted(((at, topic, body) for name in nobody.each_file(files) for at, topic, body in nobody.messages(name) if topic in (VERDICT, night_watch.WORLD, night_watch.JOINTS)), key=lambda row: row[0])
    for at, topic, body in rows:
        if topic == night_watch.JOINTS:
            joints.append((at, dict(zip(body["name"], body["position"]))))
        elif topic == night_watch.WORLD:
            had, state = night_watch.of(body, "signals", "mind", "saw", "at_us"), at
        elif body.get("settled") and night_watch.of(body, "called", "open") is True and inside(at) and body.get("line") not in seen:
            seen.add(body.get("line"))
            if state is None or at - state > STALE_S:
                lost += 1
            elif isinstance(had, int):
                lines.append((at, had))
            else:
                none += 1
    if lost:
        print(f"{lost} lines left out: no world/state in the {STALE_S} s before them")
    joints = [(at, pose) for at, pose in joints if all(name in pose for name in shift_and_find.NAMES)]
    return lines, none, [at for at, _ in joints], [pose for _, pose in joints]


def test():
    zero = dict.fromkeys(shift_and_find.NAMES, 0.0)
    # The head stands still but from 500 to 600 s, when it looks elsewhere. The lamp's clock began at 1,000,000 by the wall.
    began, times = 1_000_000.0, [1_000_000.0 + n / 5 for n in range(5_000)]
    poses = [{**zero, "base_yaw": 0.6 if 500 <= at - began < 600 else 0.0} for at in times]
    ask = lambda n, at, pictures: {"by": "stream", "what": "asked", "id": f"r-{n}-look", "at_ms": int((began + at) * 1000), "at_us": int(at * 1e6), "facts": {"cause": "look", "round": 1, "pictures": [int(one * 1e6) for one in pictures]}}  # noqa: E731
    answer = lambda n, at, text, ended="whole": {"by": "stream", "what": "answered", "id": f"r-{n}-look", "at_ms": int((began + at) * 1000), "at_us": int(at * 1e6), "facts": {"ended": ended}, "words": {"text": text}}  # noqa: E731
    no, cup = "changed: no\nthing:\nwho:\ndoing:\nseen:\nnext: x\nhurt: not at all", "**changed:** yes\nthing: new, a secret\nwho: no\nseen: A secret."

    def of(looks, line, saw):
        rows = [row for n, (pictures, came, text, *ended) in enumerate(looks) for row in (ask(n, came - 1, pictures), answer(n, came, text, *ended))]
        looks, clocks = looks_of(rows or [ask(0, 1, [])])
        (_, old, kind, told), = judged([(began + line, int(saw * 1e6))], looks, clocks, times, poses)
        assert abs(old - (line - saw)) < 0.01, old
        return kind, told and round(told)

    assert of([([100, 110], 112, no), ([100, 130], 132, no)], 140, 100) == ("may be told", 10)
    # The cup that came between: the look behind it says "the same", of the picture with the cup.
    assert of([([100, 110], 112, cup), ([110, 130], 132, no)], 140, 100) == ("something was found first", None)
    assert of([([100, 110], 112, no), ([100, 130], 132, cup)], 140, 100) == ("something was found first", None)
    assert of([([90, 95], 97, cup), ([95, 110], 112, no)], 140, 100) == ("may be told", 30), "found before the thought looked"
    assert of([([100, 130], 141, no)], 140, 100) == ("no look there since", None), "its answer came behind the line"
    assert of([([100, 130], 132, no, "failed")], 140, 100) == ("no look there since", None)
    assert of([([510, 520], 522, no)], 540, 480) == ("no look there since", None), "another place"
    assert of([([510, 520], 522, cup), ([480, 620], 622, no)], 630, 480) == ("may be told", 10), "a find elsewhere says nothing of this place"
    assert of([([110], 112, cup)], 140, 100) == ("something was found first", None)
    assert of([], 140, 100) == ("no look there since", None) and of([], 2_000, 1_500) == ("can't be placed", None)
    many = [(began + n * 100, 40.0, KINDS[0] if n % 4 == 0 else KINDS[2], 8.0 if n % 4 == 0 else None) for n in range(20)]
    assert show(many, 0) == "WORTH THE FIELD" and show([*many[1:], many[1]], 0) == "NOT WORTH IT" and show(many[:19], 1) == "no verdict, too few" and show([], 3) == "NO RESULT"
    # What is read off the bus: the settled verdicts alone, each line once, and what the world had just then.
    told = [(1, night_watch.WORLD, {"signals": {"mind": {"saw": {"at_us": 7, "what": "a secret"}}}}), (2, VERDICT, {"line": "a", "called": {"open": True, "why": "name"}}), (3, VERDICT, {"line": "a", "called": {"open": True, "why": "name"}, "settled": True}),
            (3.5, VERDICT, {"line": "a", "called": {"open": True, "why": "name"}, "settled": True}), (4, VERDICT, {"line": "b", "called": {"open": False}, "settled": True}), (5, night_watch.WORLD, {"signals": {"mind": {}}}),
            (5.5, VERDICT, {"line": "c", "called": {"open": True, "why": "name"}, "settled": True}), (6, night_watch.JOINTS, {"name": list(zero), "position": [0.0] * 5}), (7, night_watch.JOINTS, {"name": ["base_yaw"], "position": [0.0]})]
    messages, nobody.messages = nobody.messages, lambda _: iter(told)
    try:
        assert read(["x"], lambda at: True) == ([(3, 7)], 1, [6], [zero])
    finally:
        nobody.messages = messages
    print("test: green")


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("files", nargs="*")
    args.add_argument("--day")
    args.add_argument("--from", dest="first")
    args.add_argument("--to", dest="last")
    args.add_argument("--not", dest="without", action="append", default=[], help="a stretch to leave out")
    args.add_argument("--test", action="store_true")
    said = args.parse_args()
    if said.test:
        return test()
    if not (said.day and said.first and said.last and said.files):
        args.error("--day, --from, --to and BUS, please")
    a, z = nobody.seconds(said.first), nobody.seconds(said.last)
    out = [tuple(map(nobody.seconds, one.split("-"))) for one in said.without]
    of_day = lambda at: (at + 7 * 3600) % 86400  # noqa: E731
    lines, none, times, poses = read(said.files, lambda at: a <= of_day(at) < z and not any(x <= of_day(at) < y for x, y in out))
    looks, clocks = looks_of(night_watch.day_rows(said.day))
    if not times or not looks:
        return f"NO RESULT: {len(times)} readings of all five joints, {len(looks)} small looks with an answer"
    show(judged(lines, looks, clocks, times, poses), none)


if __name__ == "__main__":
    sys.exit(main())
