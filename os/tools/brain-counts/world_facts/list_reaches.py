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


def parts(entry):
    """Its fields, and those of what it holds by their own names (`heard.sound`): which of them changed is the question."""
    out = {}
    for field, value in entry.items():
        out.update({f"{field}.{inner}": of for inner, of in value.items()} if isinstance(value, dict) else {field: value})
    return out


class List:
    def __init__(self):
        self.taken, self.seq, self.full, self.oldest, self.forgot = set(), None, False, None, None
        self.had, self.last, self.when = {}, None, None
        self.kinds, self.changed, self.fields, self.lag = collections.Counter(), {}, collections.Counter(), []
        self.reach, self.anew, self.unseen, self.span = [], 0, 0, [None, None]

    def take(self, ms, body):
        told = body.get("happened")
        if not told or not body.get("at_ms"):
            return
        # The same picture in two records is one.
        if (ms, body["at_ms"]) in self.taken:
            return
        self.taken.add((ms, body["at_ms"]))
        self.span = [min(self.span[0] or ms, ms), max(self.span[1] or ms, ms)]
        n, entries = told.get("n", 0), told.get("entries") or []
        # `pai-world` begun anew counts its pictures from low again, while the numbers go on from the lamp's clock: none was missed.
        begun = self.seq is not None and body.get("seq") is not None and body["seq"] < self.seq
        if begun or self.when is not None and body["at_ms"] < self.when or self.last is not None and n < self.last:
            self.had, self.last, self.anew, self.full, self.oldest = {}, None, self.anew + 1, False, None
        self.when, self.seq = body["at_ms"], body.get("seq")
        # It is full once its oldest fell out, by whichever of its limits (entries, words, the message's bytes). A forget takes some out, too.
        oldest = entries[0]["n"] if entries else None
        if told.get("forgot_us") != self.forgot:
            self.full, self.forgot = False, told.get("forgot_us")
        elif self.oldest is not None and oldest is not None and oldest > self.oldest:
            self.full = True
        self.oldest = oldest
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
                was_parts, is_parts = parts(was), parts(one)
                for field in {*was_parts, *is_parts}:
                    if was_parts.get(field) != is_parts.get(field):
                        self.fields[one["kind"], field] += 1
                self.lag.append((ms - began) / 1000)
                self.changed[name] = one["kind"]
            began, _, name = self.had.get(number, (ms, None, (self.anew, number)))
            self.had[number] = began, one, name
        if self.full and entries:
            self.reach.append((body["at_ms"] - entries[0]["at_us"] / 1000) / 60_000)

    def told(self):
        if self.span[0] is None:
            sys.exit("NOTHING READ: no list in that stretch")
        hours = max((self.span[1] - self.span[0]) / 3_600_000, 1e-9)
        all_, changed = sum(self.kinds.values()), collections.Counter(self.changed.values())
        out = [f"{hours:.2f} h, {all_} entries, {all_ / hours:.0f} an hour; the list began anew {self.anew} times; {self.unseen} numbers never seen in a picture",
               f"Full, it reaches back {middle(self.reach):.1f} min in the middle, {middle(self.reach, 0.1):.1f} at one in ten, {min(self.reach, default=0):.1f} at least ({len(self.reach)} pictures)",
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
    assert "66 entries" in told and "2 numbers never seen" in told, told
    assert "else after it was first told: 1 of 66; 4.0 s later" in told and "unsure_us 1" in told, told
    assert "reaches back 1.1 min in the middle" in told, told
    # A new start of the lamp counts from low again: number 1 is another thing then.
    told = count([state(9, [entry(1), entry(9)]), state(1, [entry(1, face={"n": 3})])])
    assert "began anew 1 times" in told and "first told: 0 of 3" in told, told
    # Its words fill it before 64 entries do: full is when the oldest fell out.
    told = count([state(s, [entry(n) for n in range(max(1, s - 19), s + 1)]) for s in range(1, 80)])
    assert "reaches back 0.3 min in the middle" in told and "(59 pictures)" in told, told
    # A forget takes the oldest out, and that says nothing of how far it reaches.
    forgot = state(3, [entry(3)])
    forgot[2]["happened"]["forgot_us"] = 2_500_000
    told = count([state(2, [entry(1), entry(2)]), forgot])
    assert "(0 pictures)" in told, told
    # `pai-world` begun anew: the numbers jump, and nobody missed any.
    begun = lambda s, seq, entries: (lambda row: (row[0], row[1], {**row[2], "seq": seq}))(state(s, entries))
    told = count([begun(100, 900, [entry(5)]), begun(110, 1, [entry(100_000_001, at_us=109_000_000)])])
    assert "began anew 1 times; 0 numbers never seen" in told, told
    # Which part of a line changed: its words, or whose voice it was.
    told = count([state(1, [entry(1, heard={"words": "x"})]), state(3, [entry(1, heard={"words": "x", "sound": {"voice": 7}})])])
    assert "heard.sound 1" in told and "heard.words" not in told, told
    # Two records of the same minutes: each picture once.
    twice = [state(1, [entry(1)]), state(2, [entry(1), entry(2)])]
    told = count(twice + twice)
    assert "2 entries" in told and "began anew 0 times" in told, told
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
