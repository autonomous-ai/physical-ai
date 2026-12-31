#!/usr/bin/env python3
"""Each thought ends by saying when it wants to look up again: "waits for: their call, the air; again in 10". What does it say, and does it ever come to that? No model is asked, no word is printed, nothing is written.

    python3 -B its_own_wish.py RECORD [--day YYYY-MM-DD] [--from 13:30] [--to 14:30]        RECORD: the folder with `day.*.jsonl`
    python3 -B its_own_wish.py --test

By the code (`waits.rs`, `Waits::told`) every whole thought sets that time anew, whatever began it, and a thought begins by it ("looks up") only where nothing else has begun one before it was up. So with a thought every quarter of a minute its own time never comes.
Counted, by who was there:
- `says`: thoughts that name a time, and which: a quarter of them name less, the middle, a quarter more; and the same where its mood has more or less energy than its middle (`self.mood.energy`), as the lamp's liveliness could go by that
- `cut off`: the next thought began before that time was up, and how long after in the middle
- `looks up`: thoughts that began by it, and how many of them wished to do something
- `had it stood`: how often an hour it would have looked up, had each wish stood until it was up or until the lamp looked up by one, whatever else began a thought meanwhile
A stretch without a thought for longer than an hour begins anew. It shows what it says and what comes of it, not whether the time is a good one."""
import argparse
import collections
import datetime
import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "..", "qwen")]
import waits_for as W  # noqa: E402
import with_me  # noqa: E402

PLACES = ("with me", "in the room", "nobody")
MINUTE = 60_000


def thoughts(folder, since, until):
    """Every whole thought: when it was asked, when it came whole, who was there, what began it, the minutes it named, whether it wished something, its mood's energy."""
    worlds, asked = {}, {}
    for row in with_me.rows(folder):
        what, name, facts = row.get("what"), row.get("id"), row.get("facts") or {}
        if row.get("by") != "stream":
            continue
        if what == "facts":
            worlds[name] = with_me.of(row, "words", "world") or {}
        elif what == "asked" and facts.get("round") == 1 and facts.get("cause") in ("clock", "change"):
            asked[name] = (row["at_ms"], facts.get("new"), worlds.pop(name, {}))
        elif what == "answered" and name in asked:
            at, new, world = asked.pop(name)
            text = with_me.of(row, "words", "text")
            wished = with_me.wishes(text)
            if facts.get("ended") != "whole" or wished is None or not since <= at < until:
                continue
            line = W.field(text, "waits for")
            yield {"at": at, "whole": row["at_ms"], "where": with_me.where(world), "new": new, "again": W.read(line)["again"] if line else None, "line": line is not None,
                   "wished": bool(wished), "energy": with_me.of(world, "self", "mood", "energy")}


def quarters(values):
    values = sorted(values)
    return [values[min(int(len(values) * part), len(values) - 1)] for part in (0.25, 0.5, 0.75)] if values else None


def stood(found):
    """When it would have looked up, had each wish stood: the earliest time still open counts, and with a look all that is open is over."""
    due, looks, last = None, 0, None
    for one in found:
        if last is not None and one["at"] - last > 60 * MINUTE:
            due = None
        while due is not None and due <= one["at"]:
            looks, due = looks + 1, None
        if one["again"]:
            mine = one["whole"] + one["again"] * MINUTE
            due = mine if due is None else min(due, mine)
        last = one["at"]
    return looks


def report(found):
    out = [f"{len(found)} whole thoughts, {sum(one['line'] for one in found)} with the line, {sum(one['again'] is not None for one in found)} that name a time", "",
           "| who was there | thoughts | name a time | minutes: a quarter below, the middle, a quarter above | cut off by the next thought | that came, s in the middle | began by its own time | of these with a wish |", "|---|---:|---:|---|---:|---:|---:|---:|"]
    behind = {id(one): next_["at"] - one["whole"] for one, next_ in zip(found, found[1:])}
    for place in (*PLACES, "all"):
        some = [one for one in found if place in ("all", one["where"])]
        names = [one for one in some if one["again"]]
        cut = [behind[id(one)] for one in names if id(one) in behind and behind[id(one)] < one["again"] * MINUTE]
        own = [one for one in some if one["new"] == "looks up"]
        minutes = quarters([one["again"] for one in names])
        out.append(f"| {place} | {len(some)} | {len(names)} | {' · '.join(map(str, minutes)) if minutes else '–'} | {len(cut)} | {quarters(cut)[1] / 1000:.0f} | {len(own)} | {sum(one['wished'] for one in own)} |" if cut else
                   f"| {place} | {len(some)} | {len(names)} | {' · '.join(map(str, minutes)) if minutes else '–'} | 0 | – | {len(own)} | {sum(one['wished'] for one in own)} |")
    known = [one for one in found if one["again"] and isinstance(one["energy"], (int, float))]
    if len(known) >= 20:
        middle = quarters([one["energy"] for one in known])[1]
        low, high = [[one["again"] for one in known if (one["energy"] > middle) is more] for more in (False, True)]
        out += ["", f"with its mood's energy at {middle:.2f} or less: {quarters(low)[1]} min in the middle of {len(low)}; with more: {quarters(high)[1] if high else '–'} of {len(high)}"]
    named = collections.Counter(one["again"] for one in found if one["again"])
    out += ["", "the times it names, by how often: " + ", ".join(f"{minutes} min {n}" for minutes, n in named.most_common(8))]
    if len(found) > 1:
        hours = max((found[-1]["at"] - found[0]["at"]) / 3_600_000, 1 / 60)
        out += ["", f"had each wish stood: {stood(found)} looks of its own in {hours:.1f} h, {stood(found) / hours:.1f} an hour; as it is: {sum(one['new'] == 'looks up' for one in found) / hours:.1f}"]
    return out


def test():
    base = 1_798_000_000_000
    one = lambda s, again, new="a place", where="nobody", wished=False, energy=None: {"at": base + s * 1000, "whole": base + s * 1000 + 3_000, "where": where, "new": new, "again": again, "line": True, "wished": wished, "energy": energy}
    # Every 20 s a thought that wants to look up in 10 minutes: as it is it never does, had each wish stood four times in 43 minutes.
    busy = [one(n * 20, 10) for n in range(130)]
    assert stood(busy) == 4, stood(busy)
    text = "\n".join(report(busy))
    assert "| nobody | 130 | 130 | 10 · 10 · 10 | 129 | 17 | 0 | 0 |" in text and "as it is: 0.0" in text, text
    # Alone and nothing comes: it looks up by itself, twice with a wish.
    calm = [one(0, 5), one(303, 5, "looks up", wished=True), one(606, 30, "looks up", wished=True), one(700, 2, "event")]
    text = "\n".join(report(calm))
    assert "| all | 4 | 4 | 5 · 5 · 30 | 1 | 91 | 2 | 2 |" in text, text
    assert stood([one(0, 5), one(2 * 3600, 5)]) == 0 == stood([one(0, None)])
    lively = [one(n * 60, 20 if n % 2 else 5, energy=0.3 if n % 2 else 0.7) for n in range(24)]
    assert "energy at 0.70 or less" in "\n".join(report(lively)) or "with more" in "\n".join(report(lively))
    with tempfile.TemporaryDirectory() as folder:
        record = "seeing: a cup\nthe mood: still\nattending: nothing\nwaits for: their call, the air; again in ten minutes\nactions: none\n"
        rows = []
        for n, new in enumerate(("a place", "looks up")):
            at = base + n * 700_000
            rows += [{"what": "facts", "by": "stream", "id": f"s-{n}", "at_ms": at, "facts": {}, "words": {"world": {"people_in_view": 0, "self": {"mood": {"energy": 0.5}}}}},
                     {"what": "asked", "by": "stream", "id": f"s-{n}", "at_ms": at, "facts": {"round": 1, "cause": "change", "new": new}, "words": {"messages": []}},
                     {"what": "answered", "by": "stream", "id": f"s-{n}", "at_ms": at + 3_000, "facts": {"round": 1, "ended": "whole"}, "words": {"text": record}}]
        with open(os.path.join(folder, "day.1.jsonl"), "w") as file:
            file.writelines(json.dumps(row) + "\n" for row in rows)
        found = list(thoughts(folder, 0, base * 2))
    assert [(one["again"], one["new"], one["where"], one["energy"]) for one in found] == [(10, "a place", "nobody", 0.5), (10, "looks up", "nobody", 0.5)], found
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("record")
    asks.add_argument("--day")
    asks.add_argument("--from", dest="since", default="00:00")
    asks.add_argument("--to", dest="until", default="23:59")
    args = asks.parse_args()
    since, until = 0, float("inf")
    if args.day:
        since, until = [datetime.datetime.strptime(f"{args.day} {at}", "%Y-%m-%d %H:%M").replace(tzinfo=with_me.ZONE).timestamp() * 1000 for at in (args.since, args.until)]
    elif (args.since, args.until) != ("00:00", "23:59"):
        sys.exit("--from and --to want a --day")
    found = sorted(thoughts(args.record, since, until), key=lambda one: one["at"])
    if not found:
        sys.exit("not one whole thought in it")
    print("\n".join(report(found)))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
