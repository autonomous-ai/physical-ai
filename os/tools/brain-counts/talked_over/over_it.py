#!/usr/bin/env python3
"""Does somebody who talks over the lamp get a line?

    python3 -B -I over_it.py [--from HH:MM] [--to HH:MM] RUN...

RUN: a folder with bus.jsonl(.gz), a line {"t": topic, "at": unix ms, "b": body}, or a file of `pai-bus record`; several are taken together.
Topics: speaker/played, hearing/line, hearing/turn, name/heard, stop/heard, call/verdict, act/progress. It prints counts and times, no words.

1. Where a cases.jsonl(.gz) lies beside it, our Mac has played what was said, so it is known: of each line played, by when it began
   into its voice   it was sounding from 0.2 s before to 0.3 s after its beginning
   into silence     no sound of the lamp's within 1.5 s: what the same loudspeaker gets when nothing is in the way
   and whether a line has begun within it (from 0.4 s before to 0.6 s after its end), and how long after its beginning.
2. Of any record: how often a line begins while the lamp sounds, beside how often one begins in the 20 s around it, the line just before it left out (its answer
   is what sounds, so there is always one), and what else was heard in its sound without a line: a name, a stop. Lines that were open already as it began are counted apart: whoever talks on begins none."""
import argparse, bisect, collections, datetime, gzip, importlib.util, json, os

spec = importlib.util.spec_from_file_location("slow", os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "slow_answers", "slow.py"))
S = importlib.util.module_from_spec(spec)
spec.loader.exec_module(S)
S.WANTED = ("speaker/played", "hearing/line", "hearing/turn", "name/heard", "stop/heard", "call/verdict", "act/progress")
# From the first sign of its name to the line it still counts for (`NameHeard::BEFORE_US`), and how far a later one is looked for.
WITH_ITS_NAME, LATER = 1_500, 4_000
LENGTHS = ((0, 1_000, "under 1 s"), (1_000, 2_000, "1 to 2 s"), (2_000, 10 ** 9, "2 s and more"))


def read(told):
    """The lamp's own sound as (from, to), its lines and hearings, all in unix ms."""
    told = sorted(told, key=lambda one: one[0])
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress") and body.get("at_us")]
    if not clocks:
        return None
    times = [at for at, _ in clocks]

    def wall(us, at):
        here = bisect.bisect(times, at)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return (us + some[len(some) // 2]) / 1000

    sound, begun, over, names, stops, verdicts = [], {}, {}, {}, set(), {}
    for at, topic, body in told:
        if topic == "speaker/played" and body.get("level", 0) > 0:
            sound.append((wall(body["start_us"], at), wall(body["end_us"], at)))
        elif topic == "hearing/line" and body.get("line") and body.get("start_us"):
            begun.setdefault(body["line"], wall(body["start_us"], at))
            if (body.get("sound") or {}).get("for_ms") is not None:
                over[body["line"]] = begun[body["line"]] + body["sound"]["for_ms"]
        elif topic == "name/heard" and body.get("hearing"):
            names[body["hearing"]] = (wall(body["hearing"], at), max(names.get(body["hearing"], (0, 0))[1], body.get("score") or 0))
        elif topic == "stop/heard":
            stops.add(at)
        elif topic == "call/verdict" and body.get("settled") and body.get("line"):
            verdicts[body["line"]] = body["called"]
    # A second telling and the next piece are one sound with it.
    whole = []
    for a, b in sorted(sound):
        if whole and a <= whole[-1][1] + 300:
            whole[-1][1] = max(whole[-1][1], b)
        else:
            whole.append([a, b])
    return {"sound": whole, "begun": begun, "over": over, "names": list(names.values()), "stops": sorted(stops), "verdicts": verdicts}


def sounds(sound, a, b):
    here = bisect.bisect_right([one[0] for one in sound], b)
    return any(end >= a for _, end in sound[max(0, here - 3):here])


def played(heard, said):
    """Each line our Mac played: whether it fell into the lamp's voice or into silence, and when its line began, if one did."""
    begun, out = sorted(heard["begun"].values()), []
    for a, b in said:
        into = all(sounds(heard["sound"], us, us) for us in (a - 200, a, a + 300))
        quiet = not sounds(heard["sound"], a - 1_500, b + 1_500)
        if not (into or quiet):
            continue
        near = begun[bisect.bisect_left(begun, a - 400):bisect.bisect_right(begun, b + 600)]
        # One that was open already takes it in: it isn't lost, and no line of its own.
        open_already = any(start < a - 400 and heard["over"].get(name, start) > a for name, start in heard["begun"].items())
        out.append({"into": into, "ms": b - a, "late": near[0] - a if near else None, "open": open_already and not near})
    return out


def about(heard):
    """Lines and hearings while it sounds, and in the 20 s around."""
    begun = sorted(heard["begun"].values())
    count = lambda some, a, b: bisect.bisect_right(some, b) - bisect.bisect_left(some, a)
    out = collections.Counter()
    for a, b in heard["sound"]:
        out["ms"] += b - a
        out["lines"] += count(begun, a, b)
        out["open"] += any(start < a and heard["over"].get(name, start) > a + 300 for name, start in heard["begun"].items())
        for left, right in ((a - 10_000, a - 500), (b + 1_500, b + 11_000)):
            free = right - left - sum(max(0, min(right, d) - max(left, c)) for c, d in heard["sound"])
            if free > 0 and not sounds(heard["sound"], left, right):
                out["around_ms"] += free
                # The line it answers isn't chance.
                out["around"] += count(begun, left, right) - (right < a and count(begun, left, right) > 0)
        for at, score in heard["names"]:
            if a <= at <= b:
                out["names"] += score >= 0.5
                out["sure"] += score >= 0.9
                if score < 0.9:
                    continue
                if any(start - WITH_ITS_NAME <= at <= heard["over"].get(name, start) + 300 for name, start in heard["begun"].items()):
                    continue
                out["sure, no line"] += 1
                # Whoever calls over its voice can be heard as a line only later, and then the name is too long ago to be that line's.
                later = sorted((start, name) for name, start in heard["begun"].items() if WITH_ITS_NAME < start - at <= LATER)
                called = heard["verdicts"].get(later[0][1]) if later else None
                out["later: " + ("none within 4 s" if not later else "not settled" if called is None else f"called by {called.get('why')}" if called["open"] else "not called")] += 1
        out["stops"] += count(heard["stops"], a, b)
    out["times"] = len(heard["sound"])
    return out


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    every, total, runs = [], collections.Counter(), 0
    for run in args.runs:
        told = list(S.rows(run))
        if (args.begins or args.ends) and told:
            day = datetime.datetime.fromtimestamp(told[-1][0] / 1000, S.ZONE).date()
            at = lambda text: datetime.datetime.combine(day, datetime.time.fromisoformat(text)).replace(tzinfo=S.ZONE).timestamp() * 1000
            told = [one for one in told if (at(args.begins) if args.begins else 0) <= one[0] < (at(args.ends) if args.ends else float("inf"))]
        heard = read(told)
        if not heard or not heard["sound"]:
            continue
        runs += 1
        total.update(about(heard))
        for cases in (os.path.join(run, "cases.jsonl"), os.path.join(run, "cases.jsonl.gz")):
            if os.path.isdir(run) and os.path.exists(cases):
                with (gzip.open(cases, "rt") if cases.endswith(".gz") else open(cases)) as file:
                    said = [(one["from"], one["to"]) for text in file for one in json.loads(text).get("said") or [] if isinstance(one, dict) and one.get("from") and one.get("to")]
                every += played(heard, said)
    print(f"{runs} records with the lamp's own sound in them")
    if every:
        print("\n| what our Mac played | into | played | a line begins | into one open already | no line at all | begins after, middle / nine in ten |\n|---|---|---:|---:|---:|---:|---:|")
        for low, high, name in LENGTHS:
            for into, where in ((True, "its voice"), (False, "silence")):
                some = [one for one in every if one["into"] == into and low <= one["ms"] < high]
                late = [one["late"] for one in some if one["late"] is not None]
                if some:
                    print(f"| {name} | {where} | {len(some)} | {len(late)} | {sum(one['open'] for one in some)} | {sum(one['late'] is None and not one['open'] for one in some)} | " + (f"{S.middle(late):.0f} / {S.middle(late, 0.9):.0f} ms |" if late else "- |"))
    minutes, around = total["ms"] / 60_000, total["around_ms"] / 60_000
    rate = total["around"] / around if around else 0
    print(f"\nit sounded {total['times']} times, {total['ms'] / 1000:.0f} s in all; a line was open already as it began {total['open']} times")
    print(f"lines that began in its sound: {total['lines']}; in the ten seconds before and behind it, without the line it answers, one begins {rate:.1f} times a minute, so {rate * minutes:.1f} would be expected if nobody minded its talking")
    print(f"heard in its sound: something like its name {total['names']} times, surely {total['sure']}, of these with no line {total['sure, no line']}; something like a stop {total['stops']}")
    print("of those with no line, what began between 1.5 and 4 s after the name: " + (", ".join(f"{name[7:]} {many}" for name, many in total.most_common() if str(name).startswith("later: ")) or "-"))


if __name__ == "__main__":
    main()
