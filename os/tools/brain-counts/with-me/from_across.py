#!/usr/bin/env python3
"""The lamp's own time ends when somebody is turned to it (`View::with_it`, by `facing_lamp`), and with it the calm: it is asked with every thought again. How often is that
nobody but somebody across the room, who only looks this way? No model, no word, nothing written.

    python3 -B from_across.py RECORD [--from 10:07] [--to 18:17]        RECORD: the folder with `day.*.jsonl`
    python3 -B from_across.py --test

Each whole thought of the day by what its `world/state` says, the first that is so:
- **with it by more than a look**: a talk is open, a hand is on it, or somebody is in need
- **turned to it, at the lamp**: one of those who face it is near (`near`, 0.14 of the picture)
- **turned to it, had come before**: farther off, but near at some time in this visit, or known by name (`Stream::has_come`, as the skill question has it)
- **turned to it from across alone**: none of these. *This is what a mend by "who has come" would give back to the lamp's own time*
- **its own time**: nobody is turned to it

A move is an act or a look it wishes, a word a talk. It is that day's lamp, asked with every thought everywhere: so not what it does tonight, but where the calm would stop."""
import argparse, collections, datetime, sys  # noqa: E401

from with_me import MOVES, ZONE, of, rows, wishes

MORE, NEAR, CAME, ACROSS, OWN = KINDS = ("with it by more than a look", "turned to it, at the lamp", "turned to it, had come before", "turned to it from across alone", "its own time")


def names(one):
    """All that somebody in view is called by, as `Stream::sees_who_came` has it."""
    return {of(one, "visit", "id"), one.get("track"), *(one.get("ids") or [])} - {None, ""}


class Who:
    def __init__(self):
        self.came = set()

    def has_come(self, one):
        return (of(one, "visit", "id") or one.get("track")) in self.came

    def kind(self, world):
        people = world.get("people") or []
        if of(world, "here", "someone") is False:
            self.came.clear()
        for one in people:
            if one.get("near") is not False or isinstance(one.get("person"), str) or self.has_come(one):
                self.came |= names(one)
        if world.get("conversation_open") or of(world, "self", "hand", "pushed") is True or of(world, "signals", "head", "hand") is True or of(world, "signals", "in_need_us"):
            return MORE
        if not (world.get("facing_lamp") or 0) > 0:
            return OWN
        turned = [one for one in people if one.get("facing")]
        if not turned:
            return None     # it faces it, and nobody in the list does: not to be told
        return NEAR if any(one.get("near") is not False for one in turned) else CAME if any(self.has_come(one) for one in turned) else ACROSS


def thoughts(folder, since, until):
    who, worlds = Who(), {}
    for row in rows(folder):
        what, name = row.get("what"), row.get("id")
        if row.get("by") != "stream":
            continue
        if what == "facts":
            worlds[name] = who.kind(of(row, "words", "world") or {})
        elif what == "answered" and name in worlds:
            kind, wished = worlds.pop(name), wishes(of(row, "words", "text"))
            at = datetime.datetime.fromtimestamp(row["at_ms"] / 1000, ZONE)
            if wished is not None and since <= at.hour * 60 + at.minute < until:
                yield row["at_ms"], kind, wished


def count(found):
    ms, sums, times, last = collections.Counter(), collections.Counter(), collections.defaultdict(list), None
    for at, kind, wished in found:
        took = min(at - last[0], 20_000) if last and at > last[0] else 0
        if last:
            ms[last[1]] += took
            times[last[1]][-1] += took
        if not last or last[1] != kind:
            times[kind].append(0)
        last = (at, kind)
        sums[kind, "thoughts"] += 1
        sums[kind, "moves"] += any(one in MOVES for one in wished)
        sums[kind, "words"] += any(one in ("talk", "when they turn to me") for one in wished)
    return ms, sums, times


def show(ms, sums, times):
    print("| | minutes | how often | each, s, the middle | nine in ten under | thoughts an hour | with a move, an hour | with a word, an hour |\n|---|---:|---:|---:|---:|---:|---:|---:|")
    for kind in (*KINDS, None):
        if sums[kind, "thoughts"]:
            hours, its = max(ms[kind], 1) / 3_600_000, sorted(times[kind])
            print(f"| {kind or 'not to be told'} | {60 * hours:.0f} | {len(its)} | {its[len(its) // 2] / 1000:.0f} | {its[int(len(its) * .9)] / 1000:.0f} | "
                  + " | ".join(f"{sums[kind, what] / hours:.0f}" for what in ("thoughts", "moves", "words")) + " |")
    turned = sum(ms[kind] for kind in (NEAR, CAME, ACROSS))
    if turned:
        print(f"\nOf the time in which somebody was turned to it and no more, {100 * ms[ACROSS] / turned:.0f} of 100 was from across alone.")
    whole = sum(ms.values())
    print(f"Of the whole time {100 * ms[OWN] / whole:.0f} of 100 was its own, and {100 * (ms[OWN] + ms[ACROSS]) / whole:.0f} with those from across given back.")


def test():
    person = lambda visit, near, facing: {"visit": {"id": visit}, "track": "t-" + visit, "near": near, "facing": facing}
    who = Who()
    of_ = lambda *people, **more: {"people": list(people), "facing_lamp": sum(one["facing"] for one in people), **more}
    got = [who.kind(world) for world in (of_(person("a", False, True)), of_(person("a", True, True)), of_(person("a", False, True)), of_(person("b", False, True), person("a", False, False)),
                                         of_(person("b", False, False)), of_(person("b", False, True), conversation_open=True), {"facing_lamp": 1})]
    assert who.kind({**of_(person("a", False, True)), "here": {"someone": False}}) == ACROSS, "the stay is over"
    assert who.kind(of_({**person("c", False, True), "person": "p-1"})) == CAME, "known by name"
    assert got == [ACROSS, NEAR, CAME, ACROSS, OWN, MORE, None], got
    ms, sums, times = count([(0, OWN, []), (2_000, ACROSS, ["act"]), (4_000, ACROSS, ["talk"]), (6_000, OWN, []), (90_000, OWN, ["look"])])
    assert ms == {OWN: 22_000, ACROSS: 4_000} and times == {OWN: [2_000, 20_000], ACROSS: [4_000]} and sums[ACROSS, "moves"] == 1, (ms, times)
    show(ms, sums, times)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("record", nargs="?")
    given.add_argument("--from", dest="since", default="00:00")
    given.add_argument("--to", dest="until", default="24:00")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    minutes = lambda text: int(text.split(":")[0]) * 60 + int(text.split(":")[1])
    show(*count(thoughts(given.record, minutes(given.since), minutes(given.until))))


if __name__ == "__main__":
    sys.exit(main())
