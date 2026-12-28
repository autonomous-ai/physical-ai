#!/usr/bin/env python3
"""From somebody's last word until their line is over: the largest part of the wait for an answer. How much of it is the ear's, and how much the mind's?

    python3 -B line_over.py [--from HH:MM] [--to HH:MM] RUN...        RUN as slow.py reads it
    python3 -B line_over.py --test

It prints counts, clocks, times and the ends of line ids: no word anybody said, no name, no place.

It takes the answers of among.py and lays out its `line over` alone, by the last pause that was told of the line. Each part from the end of the one before:
  the ear tells    their last sound -> the pause is told (`hearing/line`, `until_us`): the silence it takes for a pause, and the words read
  the mind says    -> its first word on that pause (`call/pause`: yes, no or not known; that it is still being asked is none)
  the mind waits   -> its yes, where the first word was a no
  the ear closes   -> the line is over
How it ended: `yes`, `no, then yes`, `no` (it was over without a yes), `not known`, `no word` (over before any), `no pause told` (all of it is the ear's).

Set before the first run: there is something to mend in the mind where its two parts together take 0.3 s or more in the middle, or where without them at least a
sixth fewer answers are over 4 s."""
import argparse
import collections
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import among
import slow

PARTS = ("the ear tells", "the mind says", "the mind waits", "the ear closes")
WAYS = ("yes", "no, then yes", "no", "not known", "no word", "no pause told")


def lay_out(told):
    told = sorted(told, key=lambda one: one[0])
    answers = {one["line"]: one for one in among.lay_out(told)[0]}
    pauses, said, final = collections.defaultdict(dict), collections.defaultdict(list), {}
    for at, topic, body in told:
        name = body.get("line")
        if name not in answers:
            continue
        if topic == "hearing/line" and body.get("final"):
            final.setdefault(name, at)
        elif topic == "hearing/line" and body.get("until_us") and name not in final:
            pauses[name].setdefault(body["until_us"], at)
        elif topic == "call/pause" and body["finished"] != "asked":
            said[name, body["until_us"]].append((at, body["finished"]))
    out = []
    for name, one in answers.items():
        end = one["at"] + one["talk on"]
        over = end + one["line over"]
        marks, way, last = [end, over, over, over, over], "no pause told", max(pauses[name], default=None)
        if last is not None:
            words = [(at, word) for at, word in said[name, last] if at <= over + 1]
            first = words[0] if words else None
            yes = next((at for at, word in words if word == "yes"), None)
            way = "no word" if first is None else "yes" if first[1] == "yes" else "no, then yes" if yes else "no" if first[1] == "no" else "not known"
            marks = [end, pauses[name][last], first[0] if first else over, yes or (first[0] if first and first[1] == "not_known" else over), over]
        for n in range(1, len(marks)):
            marks[n] = min(max(marks[n], marks[n - 1]), over)
        out.append({**one, "way": way, "pauses": len(pauses[name]), **dict(zip(PARTS, (b - a for a, b in zip(marks, marks[1:]))))})
    return out


def tell(name, some):
    if not some:
        return [f"## {name}: no answer", ""]
    s = lambda ms: f"{ms / 1000:.2f}"
    over = lambda ms: sum(one > slow.SLOW_MS for one in ms)
    whole = [one["all"] for one in some]
    mind = [one["the mind says"] + one["the mind waits"] for one in some]
    out = [f"## {name}: {len(some)} answers, their line over after {s(slow.middle([one['line over'] for one in some]))} s in the middle, nine in ten {s(slow.middle([one['line over'] for one in some], 0.9))}; the whole answer {s(slow.middle(whole))} s, over 4 s: {over(whole)}", "",
           "| part | mean | the middle | nine in ten | the most | over 4 s without it |", "|---|---:|---:|---:|---:|---:|"]
    for part, ms in [(part, [one[part] for one in some]) for part in PARTS] + [("**the mind's two together**", mind)]:
        out.append(f"| {part} | {s(sum(ms) / len(ms))} | {s(slow.middle(ms))} | {s(slow.middle(ms, 0.9))} | {s(max(ms))} | {over([a - b for a, b in zip(whole, ms)])} |")
    out += ["", "| how it ended | answers | line over, the middle | of it the mind's |", "|---|---:|---:|---:|"]
    for way in WAYS:
        mine = [(one["line over"], ms) for one, ms in zip(some, mind) if one["way"] == way]
        if mine:
            out.append(f"| {way} | {len(mine)} | {s(slow.middle([a for a, _ in mine]))} | {s(slow.middle([b for _, b in mine]))} |")
    return out + [""]


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args(argv)
    said = lay_out([row for run in args.runs for row in slow.rows(run) if args.begins <= slow.clock(row[0])[:5] < args.ends])
    for name, some in (("all", said), ("somebody else talked meanwhile", [one for one in said if one["among"]]), ("nobody else talked", [one for one in said if not one["among"]])):
        print("\n".join(tell(name, some)))
    print("each answer, the longest first:")
    for one in sorted(said, key=lambda one: -one["line over"]):
        print(f"  {slow.clock(one['at'])}  line over {one['line over']:.0f}: " + ", ".join(f"{part} {one[part]:.0f}" for part in PARTS) + f"; {one['way']}, {one['pauses']} pauses told, {'others talked' if one['among'] else 'alone'}   {one['line'][-14:]}")


def test():
    base, told = 1_798_000_000_000, []
    row = lambda at, topic, **body: told.append((base + at, topic, body))

    def line(at, name, pause, words, over):
        """Speech of 1 s from `at`; the pause told, the mind's words on it and the line's end, each in ms after the last sound."""
        end = at + 1_000
        if pause is not None:
            row(end + pause, "hearing/line", line=name, start_us=at * 1000, until_us=end * 1000, words="secret")
            row(end + pause + 1, "call/pause", line=name, until_us=end * 1000, finished="asked", at_us=(end + pause + 1) * 1000)
        for ms, word in words:
            row(end + ms, "call/pause", line=name, until_us=end * 1000, finished=word, at_us=(end + ms) * 1000)
        row(end + over, "hearing/line", line=name, final=True, start_us=at * 1000, words="secret", sound={"for_ms": 1_000})
        row(end + over + 10, "call/verdict", line=name, settled=True, called={"open": True, "why": "name"}, at_us=(end + over + 10) * 1000)
        row(end + over + 900, "mind/decision", id=f"d-{name}", cause="line", cause_id=name, acts=[], said=True)
        row(end + over + 800, "act/progress", id=f"s-{name}", kind="speech", what="say", cause=f"d-{name}", status="started", took_ms=300, at_us=(end + over + 800) * 1000)

    line(0, "yes", 400, [(900, "yes")], 1_000)
    line(20_000, "waits", 400, [(900, "no"), (3_400, "yes")], 3_500)
    line(40_000, "never", 400, [(900, "no")], 5_000)
    line(60_000, "unknown", 400, [(700, "not_known")], 1_500)
    line(80_000, "silent", 400, [], 1_200)
    line(100_000, "untold", None, [], 1_100)
    # A pause before it, in the middle of the line: only the last one counts.
    row(100_500, "hearing/line", line="yes too", start_us=120_000_000, until_us=120_300_000, words="secret")
    line(120_000, "yes too", 500, [(800, "yes")], 900)
    said = {one["line"]: one for one in lay_out(told)}
    got = {name: (one["way"], *(round(one[part]) for part in PARTS)) for name, one in said.items()}
    assert got == {"yes": ("yes", 400, 500, 0, 100), "waits": ("no, then yes", 400, 500, 2_500, 100), "never": ("no", 400, 500, 4_100, 0), "unknown": ("not known", 400, 300, 0, 800),
                   "silent": ("no word", 400, 800, 0, 0), "untold": ("no pause told", 1_100, 0, 0, 0), "yes too": ("yes", 500, 300, 0, 100)}, got
    text = "\n".join(tell("all", list(said.values())))
    assert "7 answers" in text and "| no, then yes | 1 | 3.50 | 3.00 |" in text and "secret" not in text, text
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
