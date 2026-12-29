#!/usr/bin/env python3
"""It broke off in the middle of an answer, and by `by_kind.py` nobody had spoken into it. What ended it?

    python3 -B -I what_broke_it.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, with act/progress, call/verdict, hearing/line, hearing/turn, mind/decision, speaker/played, voice/saying. Of each such answer it prints, against the
moment it fell silent, what was told from 4 s before to 1.5 s after: the states of each line and whether it had words, whom it was judged to be for, how the ask ended, by whom and why,
and which decision came next, for which line. Clocks, seconds and states: no word, no name; lines are numbered.

It names a cause only where one stands there:
  a line it didn't count     somebody's line was open or not judged yet as it broke off, but had begun before the answer, or went on from before (`goes_on`)
  the asker went on          the line it answers itself was taken up again
  a newer decision           none of these, and the mind had decided anew for another line before it fell silent
  nothing told               none of these: to be read by hand

Set before any run: a cause with three or more of them is worth a piece. With fewer it is a list of single cases, and nothing is built."""
import argparse, bisect, collections, datetime, importlib.util, os, statistics

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name):
    spec = importlib.util.spec_from_file_location(name, os.path.join(HERE, name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


K = load("by_kind")
V = K.V
BEFORE, AFTER = 4 * V.S, 3 * V.S // 2
LASTS = V.S // 2          # `HearingTurn::LASTS`: a state not told anew for longer is over


def broken(told):
    clocks = {case["clock"] for case in K.cases(told) if "not said to its end" in case["wrong"]}
    says, _, words_of, _, of = V.read(told)
    began, over = K.began_over(of["hearing/turn"])
    clock = sorted((at, at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us"))
    times = [at for at, _ in clock]

    def lamp(at):
        here = bisect.bisect(times, at)
        return at * 1000 - statistics.median([one for _, one in clock[max(0, here - 10):here + 10]] or [0])

    for one in says:
        if one["clock"] not in clocks or one["kind"] != "an answer":
            continue
        end, numbers, rows, open_ones, again, newer = one["ends"], {}, [], {}, False, False
        ids = {part["of"] for part in one["parts"]}
        number = lambda line: "its own line" if line in one["answers"] else f"line {numbers.setdefault(line, len(numbers) + 1)}"
        last = {}
        for at, body in of["hearing/turn"]:
            line, state, since = body["line"], body["state"], body["since_us"]
            if since > end + AFTER:
                continue
            if since <= end:
                if lamp(at) <= end or line not in open_ones:
                    open_ones[line] = state, lamp(at)
                again |= line in one["answers"] and state in ("speaking", "resumed") and since > one["begins"]
            if last.get(line) != (state, body.get("words")) and since >= end - BEFORE:
                has = {True: ", with words", False: ", no word"}.get(body.get("words"), "")
                rows.append((since, f"{number(line)} {state}{has}"))
            last[line] = (state, body.get("words"))
        judged = {}
        for at, body in of["call/verdict"]:
            if body.get("settled") and body.get("line"):
                when = body.get("at_us") or lamp(at)
                judged.setdefault(body["line"], when)
                if end - BEFORE <= when <= end + AFTER:
                    rows.append((when, f"{number(body['line'])} judged {'for the lamp' if body['called']['open'] else 'not for it'}{', ' + body['kind'] if body.get('kind') else ''}"))
        for at, body in of["act/progress"]:
            if body["kind"] == "speech" and end - BEFORE <= body["at_us"] <= end + AFTER and body["status"] != "waits":
                rows.append((body["at_us"], f"{'its ask' if body['id'] in ids else 'another ask'} {body['status']}" + "".join(f", {name} {body[name]}" for name in ("why", "by") if body.get(name))))
        for at, body in of["mind/decision"]:
            when = lamp(at)
            if end - BEFORE <= when <= end + AFTER and body["id"] != one.get("cause"):
                rows.append((when, f"a decision for {number(body['cause_id']) if body['cause'] == 'line' else 'a ' + body['cause']}"))
                newer |= when <= end
        there = [line for line, (state, told_at) in open_ones.items() if line not in one["answers"] and (state != "ended" and told_at >= end - LASTS or state == "ended" and judged.get(line, over.get(line, 0)) >= end)]
        cause = "the asker went on" if again else "a line it didn't count" if there else "a newer decision" if newer else "nothing told"
        yield {"clock": one["clock"], "cause": cause, "sounded": (end - one["begins"]) / V.S, "rows": [((when - end) / V.S, what) for when, what in sorted(rows)]}


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    # Each run by itself: two lists may use the same ids.
    found = [(os.path.basename(run.rstrip("/"))[:28], one) for run in args.runs for one in broken([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])]
    print(f"broke off with nobody speaking into it: {len(found)}")
    for cause, count in collections.Counter(one["cause"] for _, one in found).most_common():
        print(f"  {cause}: {count}{', worth a piece' if count >= 3 and cause != 'nothing told' else ''}")
    for run, one in found:
        print(f"\n{run}  {one['clock']}  after {one['sounded']:.1f} s: {one['cause']}")
        for when, what in one["rows"]:
            print(f"  {when:+.2f}  {what}")


if __name__ == "__main__":
    main()
