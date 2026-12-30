#!/usr/bin/env python3
"""The list of what happened (`world/state`'s `happened`): how far back it reaches, and how often an entry says something else after it was first told.

    list_reaches.py BUS*.jsonl.gz --day 2026-12-30 --from 15:50 --to 16:50
    list_reaches.py --test

A thought that is away longer than the list reaches misses what fell out; one that marks a number as told misses what the entry says later. Prints numbers, kinds and names of fields only: no word, no name, no id.
"""
import argparse, collections, datetime, glob, sys

from facts_moved import ICT, read


def middle(values, share=0.5):
    values = sorted(values)
    return values[min(len(values) - 1, int(len(values) * share))] if values else 0


class List:
    def __init__(self):
        self.had, self.last, self.when = {}, None, None
        self.kinds, self.changed, self.fields, self.lag = collections.Counter(), {}, collections.Counter(), []
        self.reach, self.anew, self.unseen, self.span = [], 0, 0, [None, None]

    def take(self, ms, body):
        told = body.get("happened")
        if not told or not body.get("at_ms"):
            return
        self.span = [self.span[0] or ms, ms]
        n, entries = told.get("n", 0), told.get("entries") or []
        if self.when is not None and body["at_ms"] < self.when or self.last is not None and n < self.last:
            self.had, self.last, self.anew = {}, None, self.anew + 1
        self.when = body["at_ms"]
        for one in entries:
            number = one["n"]
            if number not in self.had:
                self.kinds[one["kind"]] += 1
                # Fell out before any picture showed it, or was never in one.
                if self.last is not None and number > self.last + 1:
                    self.unseen += number - self.last - 1
                self.last = max(self.last or 0, number)
            elif self.had[number][1] != one:
                began, was, name = self.had[number]
                for field in {*was, *one}:
                    if was.get(field) != one.get(field):
                        self.fields[one["kind"], field] += 1
                self.lag.append((ms - began) / 1000)
                self.changed[name] = one["kind"]
            began, _, name = self.had.get(number, (ms, None, (self.anew, number)))
            self.had[number] = began, one, name
        if len(entries) >= 60:
            self.reach.append((body["at_ms"] - entries[0]["at_us"] / 1000) / 60_000)

    def told(self):
        if self.span[0] is None:
            sys.exit("NOTHING READ: no list in that stretch")
        hours = max((self.span[1] - self.span[0]) / 3_600_000, 1e-9)
        all_, changed = sum(self.kinds.values()), collections.Counter(self.changed.values())
        out = [f"{hours:.2f} h, {all_} entries, {all_ / hours:.0f} an hour; the list began anew {self.anew} times; {self.unseen} numbers never seen in a picture",
               f"With 60 entries or more it reaches back {middle(self.reach):.1f} min in the middle, {middle(self.reach, 0.1):.1f} at one in ten, {min(self.reach, default=0):.1f} at least ({len(self.reach)} pictures)",
               f"Said something else after it was first told: {len(self.changed)} of {all_}; {middle(self.lag):.1f} s later in the middle, {middle(self.lag, 0.9):.1f} at nine in ten",
               "", "| kind | entries | changed later | what changed, how often |", "|---|---:|---:|---|"]
        for kind, count in self.kinds.most_common():
            what = ", ".join(f"{field} {times}" for (of, field), times in self.fields.most_common() if of == kind)
            out.append(f"| {kind} | {count} | {changed[kind]} | {what} |")
        return "\n".join(out)


def count(rows):
    held = List()
    for topic, ms, body in rows:
        if topic == "world/state":
            held.take(ms, body)
    return held.told()


def test():
    entry = lambda n, **more: {"n": n, "kind": "facing", "at_us": n * 1_000_000, "since_us": n * 1_000_000, **more}
    state = lambda s, entries: ("world/state", 1_798_600_000_000 + s * 1000, {"at_ms": s * 1000, "happened": {"n": max(one["n"] for one in entries), "entries": entries}})
    told = count([state(1, [entry(1)]), state(2, [entry(1), entry(2)]), state(5, [entry(1, unsure_us=4), entry(2), entry(5)]), state(70, [entry(n) for n in range(5, 69)])])
    assert "67 entries" in told and "2 numbers never seen" in told, told
    assert "else after it was first told: 1 of 67; 4.0 s later" in told and "unsure_us 1" in told, told
    assert "reaches back 1.1 min in the middle" in told, told
    # A new start of the lamp counts from low again: number 1 is another thing then.
    told = count([state(9, [entry(1), entry(9)]), state(1, [entry(1, face={"n": 3})])])
    assert "began anew 1 times" in told and "first told: 0 of 3" in told, told
    print("ok")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("bus", nargs="*")
    for name in ("--day", "--from", "--to"):
        parser.add_argument(name, dest=name.strip("-") + "_")
    parser.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if args.test:
        return test()
    start = end = None
    if args.day_:
        start, end = (datetime.datetime.strptime(f"{args.day_} {text}", "%Y-%m-%d %H:%M").replace(tzinfo=ICT).timestamp() * 1000 for text in (args.from_, args.to_))
    print(count(read(sorted(p for path in args.bus for p in (glob.glob(path) or [path])), start, end)))


if __name__ == "__main__":
    main()
