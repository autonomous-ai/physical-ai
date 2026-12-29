#!/usr/bin/env python3
"""`pai-speak`'s row, kind by kind, from what a real lamp wrote down.

    python3 -B -I by_kind.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, a lamp's own record on one build. Each time it answered somebody is one case, in one kind. It prints counts, clocks and seconds, no word.

| kind | which answers | right if, beside its first sound within 1 s of being asked for (`act/progress`, `took_ms`) |
|---|---|---|
| a short answer | under 10 s, nobody spoke into it | said to its end, no hole of 0.1 s and more |
| a long story | 10 s and more, nobody spoke into it | the same |
| you talk over it | a line with words began while it sounded | for the lamp: silent within 0.5 s of the line's beginning. For somebody else: said to its end |

An answer that only a line *without a word* broke into stays in the first two kinds, and there it's wrong if it stood still or ended by it: nobody had said anything. So the row falls by
what a person would call a fault, and by nothing else. A stop has its own judge (the laptop team's model). The other three kinds have lists of their own (`../how_it_speaks`)."""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
LONG, SOON_MS, SILENT, HOLE = 10 * V.S, 1_000, 500_000, 100_000
KINDS = ("a short answer", "a long story", "you talk over it")


def cases(told):
    says, _, words_of, verdicts, of = V.read(told)
    began, there = {}, set()
    for _, body in of["hearing/turn"]:
        if body["state"] == "goes_on":
            there.add(body["line"])
        elif body["state"] == "speaking":
            began.setdefault(body["line"], body["since_us"])
    took = {}
    for _, body in of["act/progress"]:
        if body["kind"] == "speech" and body["status"] == "started":
            took.setdefault(body["id"], body["took_ms"])
    for one in says:
        if one["kind"] != "an answer":
            continue
        into = [line for line, since in began.items() if line not in there and line not in one["answers"] and one["begins"] < since < one["ends"] + 150_000]
        spoke = [line for line in into if words_of.get(line)]
        whole = one["ended"] in (None, "whole") and not (one["act"] and one["act"]["status"] != "done")
        holes = [after["start_us"] - part["end_us"] for parts in one["asks"] for part, after in zip(parts, parts[1:]) if after["start_us"] - part["end_us"] >= HOLE]
        first = took.get(one["id"])
        wrong = []
        if first is None or first > SOON_MS:
            wrong.append("late" if first else "its first sound isn't told")
        sounds = sum(part["end_us"] - part["start_us"] for part in one["parts"])
        kind = KINDS[2] if spoke else KINDS[1] if sounds >= LONG else KINDS[0]
        if spoke:
            for_it = [line for line in spoke if verdicts.get(line)]
            if for_it:
                since = min(began[line] for line in for_it)
                last = max((part["end_us"] for part in one["parts"] if part["level"] >= V.SOUNDS), default=0)
                stood = [part["end_us"] for parts in one["asks"] for part, after in zip(parts, parts[1:]) if after["start_us"] - part["end_us"] >= HOLE and part["end_us"] >= since]
                if min([last] + stood) > since + SILENT:
                    wrong.append("talked on over whoever spoke to it")
            elif not whole:
                wrong.append("ended by somebody else's words")
        else:
            if not whole:
                wrong.append("not said to its end")
            if holes:
                wrong.append("stood still for a sound without a word" if into else "a hole in its sound")
        yield {"clock": one["clock"], "kind": kind, "seconds": sounds / V.S, "first": first, "wrong": wrong}


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    # Each run by itself: a list has a clock and a build of its own.
    found = [(run, one) for run in args.runs for one in cases([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])]
    print("| kind | right | of | of 10 | what was wrong |\n|---|---:|---:|---:|---|")
    for kind in KINDS:
        some = [one for _, one in found if one["kind"] == kind]
        right = sum(not one["wrong"] for one in some)
        why = collections.Counter(what for one in some for what in one["wrong"])
        print(f"| {kind} | {right} | {len(some)} | {10 * right / len(some):.1f} | {', '.join(f'{what} {count}' for what, count in why.most_common()) or '–'} |" if some else f"| {kind} | 0 | 0 | – | nothing on this lamp |")
    print(f"all: {sum(not one['wrong'] for _, one in found)} of {len(found)}, virtual 0")
    print("\nthe wrong ones:")
    for run, one in found:
        if one["wrong"]:
            print(f"  {os.path.basename(run.rstrip('/'))[:28]}  {one['clock']}  {one['kind']}, {one['seconds']:.1f} s, first sound {one['first']} ms: {', '.join(one['wrong'])}")


if __name__ == "__main__":
    main()
