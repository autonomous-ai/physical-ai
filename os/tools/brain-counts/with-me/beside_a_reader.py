#!/usr/bin/env python3
"""Somebody sits beside it for half an hour and reads: nobody comes, nobody speaks. What does it still do by itself with "what stays is no news" (`af2bbd47a6`)? The PM's question of 29 Dec, 13:11.

    python3 -B beside_a_reader.py RECORD [--day YYYY-MM-DD] [--from 08:02] [--to 12:38]        RECORD: the folder with `day.*.jsonl`, of a build before it
    python3 -B beside_a_reader.py --test

No model is asked, no word is printed, nothing is written. **Beside a reader**: thoughts with one person in view by `world/state`, no talk with it open, its name not called and nobody heard for a minute. *Second row, wider:* the same, whoever speaks
in the room. The time is what lies between one such thought and the next, at most 30 s of it. In it, an hour:
- **finds of its own**: its second look told a thing or the light as different there; *again*: by its words told within ten minutes before
- **asked by then**: thoughts that this build would still ask, by a find of a thing, an event that is news there (`what_is_left.NEWS`), or somebody waiting; and the wishes that came with just these thoughts, to move or anything at all
- *today*: thoughts that were asked, and their wishes to move
A yawn or a sip counts for that build as well and isn't in this record's world: so *asked* is a little low.

**The PM's bar, before the run:** three finds an hour or more beside a reader: alive enough, the build stays. None: switched off, and it waits for a mend. Under half an hour of such time: too little to say."""
import argparse
import collections
import datetime

import what_is_different as differs
import what_is_left as left
import why_it_moved as why
from with_me import MOVES, ZONE, moments, of
import re

MINUTE, GAP = 60_000, 30_000
ROWS = ("beside a reader, nobody heard for a minute", "one person in view, whoever speaks in the room")


def places(one):
    """Which rows a thought stands in."""
    world = one["world"]
    long = lambda ms: not isinstance(ms, (int, float)) or ms >= MINUTE
    if world.get("people_in_view") != 1 or one["talk"] or not long(of(world, "heard", "called_ms_ago")):
        return ()
    return ROWS if long(of(world, "heard", "spoke_ms_ago")) else ROWS[1:]


def things(one, late):
    """[whether told before] for each thing or light that its second look found different."""
    found = []
    for told in why.DIFFERENT.findall(one["messages"][-1][1]):
        said = set(re.findall(r"[a-z]+", told.lower()))
        if said & differs.SOMEBODY:
            continue
        words = {word for word in said if len(word) > 3}
        found.append(any(one["at"] - at < why.LATELY and words and len(words & old) * 2 > len(words) for at, old in late))
        late.append((one["at"], words))
    return found


def count(found):
    sums, by, late, told, before = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter), [], set(), None
    for one in sorted(found, key=lambda one: one["at"]):
        lines = [line for line in why.DIFFERENT.findall(one["messages"][-1][1])]
        # What was found is told for as long as there is room: it counts once.
        fresh = {**one, "messages": [("user", "".join(f'this is different there now: "{line}"\n' for line in lines if line not in told))]}
        told = set(lines)
        finds, rows = things(fresh, late), places(one)
        for row in rows:
            its = sums[row]
            its["ms"] += min(one["at"] - before[0], GAP) if before and row in before[1] else 0
            its["found"] += len(finds)
            its["again"] += sum(finds)
            moves = any(kind in MOVES for kind in one["wished"])
            if why.ONLY_THINKS not in one["messages"][-1][1]:
                its["today"] += 1
                its["today moves"] += moves
                kind, news = left.row(one)
                if finds or kind in (left.NEWS, left.WAITS):
                    its["asked"] += 1
                    its["moves"] += moves
                    its["wishes"] += bool(one["wished"])
                    by[row].update(news | ({"a find of its own"} if finds else set()) or {"somebody waits"})
        before = (one["at"], rows)
    return sums, by


def tell(sums, by):
    print("an hour | minutes | finds of a thing | again within ten minutes | asked by then | with any wish | with a move | *today: asked* | *today: with a move*\n|---|---:|---:|---:|---:|---:|---:|---:|---:|".replace("an hour", "| an hour", 1).replace("move*\n", "move* |\n", 1))
    for row in ROWS:
        its = sums[row]
        rate = lambda name: f"{its[name] * 3_600_000 / its['ms']:.1f}" if its["ms"] else "-"
        print(f"| {row} | {its['ms'] / MINUTE:.0f} | " + " | ".join(rate(name) for name in ("found", "again", "asked", "wishes", "moves", "today", "today moves")) + " |")
    for row in ROWS:
        print(f"\nasked by, {row}: " + (" · ".join(f"{name} {n}" for name, n in by[row].most_common()) or "nothing"))
    its = sums[ROWS[0]]
    finds = its["found"] * 3_600_000 / its["ms"] if its["ms"] else 0
    print("\n" + ("under half an hour: too little to say" if its["ms"] < 30 * MINUTE else "three finds an hour or more: alive enough" if finds >= 3 else "none: switched off beside a reader" if not finds else "fewer than three finds an hour: the PM's word"))


def test():
    look = [next(iter(MOVES))]
    told = lambda words: f'What has happened since, oldest first:\n  - 3 s ago, you looked where you had looked 2 min before, and this is different there now: "{words}"\n'
    page = lambda at, text="", wished=(), world=None, **more: {"at": at, "messages": [("user", text)], "wished": list(wished), "waits": False, "talk": False, "turned": True, "world": {"people_in_view": 1, **(world or {})}, **more}
    found = [page(0), page(10_000, told("a green bottle beside the keyboard"), look), page(20_000, told("a green bottle beside the keyboard"), look), page(100_000, told("the green bottle beside that keyboard")),
             page(110_000, told("the man leans forward")), page(120_000, "Events since the last moment:\n  - 0 s ago: laughed\n", ["talk"]), page(130_000, world={"heard": {"spoke_ms_ago": 5_000}}),
             page(140_000, world={"people_in_view": 2}), page(150_000, talk=True), page(160_000, why.ONLY_THINKS)]
    sums, by = count(found)
    its = sums[ROWS[0]]
    assert (its["ms"], its["found"], its["again"]) == (70_000, 2, 1), dict(its)
    assert (its["asked"], its["moves"], its["wishes"], its["today"], its["today moves"]) == (3, 1, 2, 6, 2), dict(its)
    assert sums[ROWS[1]]["ms"] == 80_000 and by[ROWS[0]] == {"a find of its own": 2, "laughed": 1}, (dict(sums[ROWS[1]]), by)
    tell(sums, by)
    print("ok")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--day", default=datetime.datetime.now(ZONE).strftime("%Y-%m-%d"))
    given.add_argument("--from", dest="begin", default="08:02")
    given.add_argument("--to", default="12:38")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    return tell(*count(moments(given.record, ms(given.begin), ms(given.to))))


if __name__ == "__main__":
    main()
