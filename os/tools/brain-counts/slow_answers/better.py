#!/usr/bin/env python3
"""A line is read twice: at once, and once more by the better reader. What does waiting for the better words win, and what does it cost?

    python3 -B -I better.py [--from HH:MM] [--to HH:MM] [--quick MS] RUN...        beside slow.py; RUN as there

It prints counts, times and line ids, no word anybody said. `--words` prints both readings of each line that is answered and reads otherwise,
to be judged by eye *on the computer the record lies on*: nothing of that is to be posted or sent anywhere.
`--quick`: how long the better words would take if they were read while they are said (270 ms by hear-m2's count of 28 Dec)."""
import argparse, collections, importlib.util, os, re, sys

spec = importlib.util.spec_from_file_location("slow", os.path.join(os.path.dirname(os.path.abspath(__file__)), "slow.py"))
S = importlib.util.module_from_spec(spec)
spec.loader.exec_module(S)
NAME = re.compile(r"\blamp\b", re.I)


def plain(words):
    return re.sub(r"[^\w' ]+", " ", (words or "").lower()).split()


def apart(a, b):
    """How many words have to be changed, put in or taken out to make the one of the other."""
    row = list(range(len(b) + 1))
    for n, one in enumerate(a, 1):
        last, row[0] = row[0], n
        for m, other in enumerate(b, 1):
            last, row[m] = row[m], min(row[m] + 1, row[m - 1] + 1, last + (one != other))
    return row[-1]


def readings(told):
    """Each line that was read twice: both readings, how the second went and when each came, and what it was settled as."""
    lines = {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "hearing/line" and body.get("final"):
            line = lines.setdefault(body["line"], {"at": at, "first": None, "came": None, "why": None, "open": None})
            again = body.get("again")
            if line["first"] is None and again in (None, "coming"):
                line["first"] = (at, plain(body.get("words")), bool(NAME.search(body.get("words") or "")), body.get("words"))
            elif again in ("better", "none", "not_read") and line["came"] is None:
                line["came"], line["how"], line["second"] = at, again, (plain(body.get("words")), bool(NAME.search(body.get("words") or "")), body.get("words"))
        elif topic == "call/verdict" and body.get("settled") and body.get("line") in lines and lines[body["line"]]["open"] is None:
            lines[body["line"]].update(open=body["called"]["open"], why=body["called"].get("why"), settled=at)
    return {name: line for name, line in lines.items() if line["first"] and line["came"]}


def judge(line):
    """What the second reading changed."""
    _, first, named, _ = line["first"]
    second, called, _ = line["second"]
    if line["how"] == "not_read":
        return "it failed: the first words count"
    if line["how"] == "none" or not second:
        return "no words at all: a sound" if first else "nothing in either"
    if named != called:
        return "the name, only in the better one" if called else "the name, only in the first one"
    many = apart(first, second)
    return "word for word the same" if not many else "one word" if many == 1 else "two or three words" if many < 4 else "four words and more"


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("--quick", type=float, default=270)
    asks.add_argument("--words", action="store_true")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    told = [row for run in args.runs for row in S.rows(run)]
    hour = lambda at: S.clock(at)[:5]
    told = [row for row in told if (args.begins or "00:00") <= hour(row[0]) < (args.ends or "24:00")]
    twice = readings(told)
    answered = {one["line"]: one for one in S.answers(told, {}, [])}
    finals = {body["line"] for _, topic, body in told if topic == "hearing/line" and body.get("final")}
    print(f"{len(finals)} lines, read twice {len(twice)}, answered aloud {len(answered)}, of these read twice {sum(name in twice for name in answered)}\n")
    kinds = {"answered": [n for n in twice if n in answered], "for the lamp, not answered aloud": [n for n in twice if twice[n]["open"] and n not in answered],
             "for somebody else": [n for n in twice if twice[n]["open"] is False], "never settled": [n for n in twice if twice[n]["open"] is None]}
    rows = ["word for word the same", "one word", "two or three words", "four words and more", "the name, only in the better one", "the name, only in the first one",
            "no words at all: a sound", "nothing in either", "it failed: the first words count"]
    print("| what the better reading changed | " + " | ".join(kinds) + " |\n|---|" + "---:|" * len(kinds))
    for row in rows:
        print(f"| {row} | " + " | ".join(str(sum(judge(twice[n]) == row for n in names)) for names in kinds.values()) + " |")
    print("\nfrom the first reading of the whole line to the better one, ms:")
    for kind, names in kinds.items():
        waits = [twice[n]["came"] - twice[n]["first"][0] for n in names]
        if waits:
            print(f"  {kind}: the middle {S.middle(waits):.0f}, nine in ten {S.middle(waits, 0.9):.0f}, together {sum(waits) / 1000:.0f} s")
    # Of the answers: only what lay before the verdict was waited for.
    some = list(answered.values())
    if not some:
        return
    slow = [one for one in some if one["all"] > S.SLOW_MS]
    without = lambda one, keeps: one["all"] - max(one["reread"] - keeps, 0)
    print(f"\n| {len(some)} answers | the middle, s | nine in ten, s | over 4 s |\n|---|---:|---:|---:|")
    for name, keeps in (("as they were", float("inf")), (f"the better words {args.quick:.0f} ms after the first", args.quick), ("with no wait for them", 0)):
        times = [without(one, keeps) for one in some]
        print(f"| {name} | {S.middle(times) / 1000:.1f} | {S.middle(times, 0.9) / 1000:.1f} | {sum(one > S.SLOW_MS for one in times)} |")
    waited = [one["reread"] for one in some if one["reread"] > 0]
    print(f"\nwaited for them before it was settled: {len(waited)} answers, the middle {S.middle(waited):.0f} ms, nine in ten {S.middle(waited, 0.9):.0f} ms")
    named = lambda one: one["line"] in twice and (twice[one["line"]]["first"][2] or twice[one["line"]]["second"][1])
    why = collections.Counter(("name in the words" if named(one) else "no name in the words") + ", settled by " + str(twice.get(one["line"], {}).get("why")) for one in slow)
    print("the slow ones: " + (", ".join(f"{what} {n}" for what, n in why.most_common()) or "none"))
    for one in slow:
        line = twice.get(one["line"])
        print(f"  {S.clock(one['at'])}  {one['all'] / 1000:.1f} s, of it {one['reread'] / 1000:.1f} s for the better words" + (f": {judge(line)}" if line else ": read once") + f"   {one['line'][-22:]}")
    if args.words:
        print("\nNOT TO BE POSTED: both readings of what was answered and reads otherwise")
        for name in kinds["answered"]:
            if judge(twice[name]) != "word for word the same":
                print(f"  {S.clock(twice[name]['at'])}  {judge(twice[name])}\n    first:  {twice[name]['first'][3]}\n    better: {twice[name]['second'][2]}")


if __name__ == "__main__":
    main()
