#!/usr/bin/env python3
"""What holds a line open, before anybody reads it? Beside slow.py, whose first part ("settled") it cuts further.

    python3 -B -I held.py [--from HH:MM] [--to HH:MM] RUN...

RUN as slow.py takes it, with one topic more: `call/pause`. It prints counts, times and line ids: no word anybody said.

Of each line that was answered aloud, in the order they come:
  went_on   from the first pause of the line to its last speech: somebody spoke on in it, whoever that was. NOT in slow.py's times,
            which begin at the last speech: whoever had asked before that waited this long besides
  words     from the last speech -> its words are there at that pause (`hearing/line` with `until_us`)
  judged    -> the mind has said whether they have finished (`call/pause`: yes, no, not known)
  held      -> the line is over (`hearing/turn` ended)
  read      -> its first reading as a whole line (`hearing/line`, final)
and why it was over: `yes` (finished), `no` (in the middle, so its silence ended it), `not_known`, or `sound` (nobody was asked, or
nobody said anything in time)."""
import argparse, bisect, collections, datetime, importlib.util, os

spec = importlib.util.spec_from_file_location("slow", os.path.join(os.path.dirname(os.path.abspath(__file__)), "slow.py"))
S = importlib.util.module_from_spec(spec)
spec.loader.exec_module(S)
S.WANTED += ("call/pause",)
PARTS = ("went_on", "words", "judged", "held", "read")
FIRST_US = 200_000  # the ear tells a pause once it has lasted so long, and the last one is the end of their speech


def lines(told):
    """How each line came to its end, by its id, in ms; the programs' own clock alone, but for when a reading was told."""
    told = sorted(told, key=lambda one: one[0])
    clocks = [(at, at * 1000 - body["at_us"]) for at, topic, body in told if topic in ("call/verdict", "act/progress", "call/pause") and body.get("at_us")]
    times = [at for at, _ in clocks]

    def own(at):
        here = bisect.bisect(times, at)
        some = sorted(clock for _, clock in clocks[max(0, here - 10):here + 10])
        return at * 1000 - some[len(some) // 2]

    if not clocks:
        return {}
    made = collections.defaultdict(lambda: {"pauses": set(), "words": {}, "said": collections.defaultdict(list), "ended": None, "end": None, "final": None})
    for at, topic, body in told:
        one = made[body["line"]] if body.get("line") else None
        if one is None:
            continue
        if topic == "hearing/turn":
            if body["state"] == "pausing":
                one["pauses"].add(body["since_us"])
            elif body["state"] == "ended" and one["ended"] is None:
                one["ended"] = body["since_us"]
        elif topic == "hearing/line" and body.get("until_us") and not body.get("since_name") and body.get("words"):
            one["words"].setdefault(body["until_us"], own(at))
        elif topic == "hearing/line" and body.get("final") and one["final"] is None:
            one["final"] = own(at)
            if body.get("sound"):
                one["end"] = body["start_us"] + body["sound"]["for_ms"] * 1000
        elif topic == "call/pause" and body.get("finished") in ("yes", "no", "not_known"):
            one["said"][body["until_us"]].append((body["at_us"], body["finished"]))
    out = {}
    for name, one in made.items():
        if None in (one["end"], one["ended"], one["final"]):
            continue
        # The end is told in whole milliseconds.
        last = min(one["pauses"] | one["words"].keys() | one["said"].keys() | {one["end"]}, key=lambda us: abs(us - one["end"]))
        last = last if abs(last - one["end"]) <= FIRST_US else one["end"]
        before = [us for us in one["pauses"] if us < last - FIRST_US]
        said = [(at, what) for at, what in sorted(one["said"].get(last, [])) if at <= one["ended"] + 50_000]
        why = said[-1][1] if said else "sound"
        marks = [last, one["words"].get(last, last), said[0][0] if said else None, one["ended"], one["final"]]
        for n in range(1, len(marks)):
            marks[n] = marks[n - 1] if marks[n] is None else max(marks[n], marks[n - 1])
        # What the mind said of the first pause: it can have been a yes that came once somebody spoke on.
        first = min(before) if before else None
        at_first = next((what for _, what in sorted(one["said"].get(first, []))), "nothing") if before else None
        out[name] = {"went_on": (last - first) / 1000 if before else 0, "pauses": len(before) + 1, "why": why, "at_first": at_first,
                     **{part: (b - a) / 1000 for part, a, b in zip(PARTS[1:], marks, marks[1:])}}
    return out


def tell(name, some):
    if not some:
        return [f"## {name}: no answer"]
    slow = [one for one in some if one["all"] > S.SLOW_MS]
    others = [one for one in some if one not in slow]
    late = [one for one in some if one["all"] + one["went_on"] > S.SLOW_MS]
    out = [f"## {name}: {len(some)} answers, over 4 s: {len(slow)}; over 4 s from the line's first pause: {len(late)}", "",
           "| ms | " + " | ".join(PARTS) + " | all, as slow.py |", "|---|" + "---:|" * (len(PARTS) + 1)]
    for what, which, of in (("the others, middle", others, 0.5), ("the others, nine in ten", others, 0.9), ("the slow ones, middle", slow, 0.5), ("the slow ones, nine in ten", slow, 0.9)):
        out.append(f"| {what} | " + " | ".join(f"{S.middle([one[part] for one in which], of):.0f}" for part in (*PARTS, "all")) + " |")
    out += ["", "| how the line came to its end | " + " | ".join(("yes", "no", "not_known", "sound")) + " |", "|---|" + "---:|" * 4]
    for what, which in (("the others", others), ("the slow ones", slow)):
        count = collections.Counter(one["why"] for one in which)
        out.append(f"| {what} | " + " | ".join(str(count[why]) for why in ("yes", "no", "not_known", "sound")) + " |")
    went = [one for one in some if one["went_on"]]
    count = collections.Counter(one["at_first"] for one in went)
    out += ["", f"somebody spoke on after the first pause in {len(went)} of {len(some)}, {sum(one in slow for one in went)} of them slow ones; of that first pause the mind had said: "
            + (", ".join(f"{what} {many}" for what, many in count.most_common()) or "-")]
    for one in sorted(late, key=lambda one: one["at"]):
        out.append(f"  {S.clock(one['at'])}  {one['all'] / 1000:.1f} s, {(one['all'] + one['went_on']) / 1000:.1f} from the first of {one['pauses']} pauses ({one['at_first'] or '-'})   "
                   + " ".join(f"{part} {one[part]:.0f}" for part in PARTS if one[part] >= 1) + f"   by {one['why']}   {one['line'][-22:]}")
    return out


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins")
    asks.add_argument("--to", dest="ends")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    told = [row for run in args.runs for row in S.rows(run)]
    how = lines(told)
    answered = {one["line"]: one for one in S.answers(told, {}, [])}
    some = sorted(({**one, **how[name]} for name, one in answered.items() if name in how), key=lambda one: one["at"])
    had = collections.Counter(topic for _, topic, _ in told)
    print(f"read: {dict(had)}; answered aloud {len(answered)}, {len(some)} of them with how their line ended")
    if not some:
        return
    day = datetime.datetime.fromtimestamp(some[-1]["at"] / 1000, S.ZONE).date()
    at = lambda text: datetime.datetime.combine(day, datetime.time.fromisoformat(text)).replace(tzinfo=S.ZONE).timestamp() * 1000
    begins, ends = at(args.begins) if args.begins else 0, at(args.ends) if args.ends else float("inf")
    some = [one for one in some if begins <= one["at"] < ends]
    print("\n".join(tell(f"{args.begins or 'from the first'} to {args.ends or 'the last'}", some)))


if __name__ == "__main__":
    main()
