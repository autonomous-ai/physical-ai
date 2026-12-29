#!/usr/bin/env python3
"""Somebody spoke to the lamp while it was talking, and it talked on over them. Did it never fall silent, or did it go on too soon, and at whose word?

    python3 -B -I talked_on.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, with act/progress, call/pause, call/verdict, hearing/line, hearing/turn, mind/decision, speaker/played, voice/saying. The answers are those of `by_kind.py` with "talked
on over whoever spoke to it"; the line is each that began over them and was judged to be for the lamp. For each it prints when the voice stood still and went on, against the line's beginning, and
what stood of that line as it went on. "Not for you" and "no word" stand until the opposite is told: that somebody goes on speaking takes back neither (`desk.rs`, `to_others` and `wordless`), so the
last thing told isn't always the reason. Silent is where no piece of it was played: its own soft moment between two words is none, nor is a piece the record lost (`silence()` in
`by_kind.py`). And what is told less than REACH before its sound can't have let it go on any more, as the sound was on its way by then. Clocks, seconds and states: no word, no name.

  never silent        it sounded on for half a second and more behind the line's beginning, without a silence of 0.1 s
  "not for you"       a verdict, or the mind's word at a pause (`call/pause`), said that the line isn't for the lamp, and in the end it was
  "no word"           the ear said that there's no word in it, and in the end there were
  it had ended        the line was told as over, so whoever spoke had made a pause as long as an end
  a pause             the last told was a pause: nobody had said more, and it went on all the same
  nothing             none of these

Set before any run: a cause with three or more of them is named to its owner. With fewer it's a list of single cases, and nothing is built."""
import argparse, bisect, collections, datetime, importlib.util, os, statistics

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("by_kind", os.path.join(HERE, "by_kind.py"))
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
V = K.V
# From "not for you" to its sound it was 0.09 s twice in the first print, so what lets it go on can be told as late as that; a step of the voice and the card's own 40 ms are the least.
STILL, REACH = 100_000, 50_000
V.TOPICS = (*V.TOPICS, "call/pause")


def stands(told):
    """Which of what was told of a line let the voice go on: the newest of "not for you" and "no word" that nothing has taken back, else the last told."""
    kept, last = {}, None
    for when, what, state in sorted(told, key=lambda event: event[0]):
        if what in ('"not for you"', '"no word"'):
            kept.pop(what, None)
            kept[what] = when
        elif state in ("judged for it", "at a pause: for it"):
            kept.pop('"not for you"', None)
        elif what == "a word":
            kept.pop('"no word"', None)
            continue
        last = what
    return list(kept)[-1] if kept else last or "nothing"


def talked_on(told):
    wrong = {case["clock"] for case in K.cases(told) if "talked on over whoever spoke to it" in case["wrong"]}
    says, _, words_of, verdicts, of = V.read(told)
    began, over = K.began_over(of["hearing/turn"])
    clock = sorted((at, at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us"))
    times = [at for at, _ in clock]

    def lamp(at):
        here = bisect.bisect(times, at)
        return at * 1000 - statistics.median([one for _, one in clock[max(0, here - 10):here + 10]] or [0])

    # What was told of each line, by when it was told and not by since when it was so: the voice can go by nothing earlier.
    events = collections.defaultdict(list)
    for at, body in of["hearing/turn"]:
        if body.get("words") is True:
            events[body["line"]].append((lamp(at), "a word", "with words"))
        what = '"no word"' if body.get("words") is False else {"ended": "it had ended", "pausing": "a pause"}.get(body["state"])
        events[body["line"]].append((lamp(at), what, body["state"]))
    for at, body in of["call/verdict"]:
        if body.get("line"):
            events[body["line"]].append((body.get("at_us") or lamp(at), None if body["called"]["open"] else '"not for you"', "judged for it" if body["called"]["open"] else "judged not for it"))
    for at, body in of["call/pause"]:
        if body.get("to_others") is not None:
            events[body["line"]].append((body.get("at_us") or lamp(at), '"not for you"' if body["to_others"] else None, "at a pause: for others" if body["to_others"] else "at a pause: for it"))
    for one in says:
        if one["clock"] not in wrong or one["kind"] != "an answer":
            continue
        for line, since in began.items():
            if line in one["answers"] or not one["begins"] < since < one["ends"] + 150_000 or not words_of.get(line) or not verdicts.get(line):
                continue
            end = over.get(line, one["ends"])
            spans = []
            for parts in one["asks"]:
                played = sorted((part for part in parts if part["end_us"] > since and part["to"] > part["from"]), key=lambda part: part["start_us"])
                for n, part in enumerate(played):
                    if n and K.silence(played[n - 1], part) < STILL:
                        spans[-1][1] = max(spans[-1][1], part["end_us"])
                    else:
                        spans.append([part["start_us"], part["end_us"]])
            # One part of an answer behind the other, with nothing between them, is one sound.
            whole, spans = sorted(spans), []
            for start, stop in whole:
                if spans and start - spans[-1][1] < STILL:
                    spans[-1][1] = max(spans[-1][1], stop)
                else:
                    spans.append([start, stop])
            again = [start for start, _ in spans if since + STILL <= start < end]
            causes = []
            if spans and spans[0][0] <= since + STILL and spans[0][1] >= since + K.SILENT:
                causes.append(("never silent", (spans[0][1] - since) / V.S))
            for start in again:
                causes.append((stands([event for event in events[line] if event[0] <= start - REACH]), (start - since) / V.S))
            yield {"clock": one["clock"], "causes": causes, "spoke": (end - since) / V.S, "spans": [((max(start, since) - since) / V.S, (stop - since) / V.S) for start, stop in spans if start < end],
                   "told": [((when - since) / V.S, state) for when, _, state in sorted(events[line], key=lambda event: event[0])]}


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    # Each run by itself: two lists may use the same ids.
    found = [(os.path.basename(run.rstrip("/"))[:28], one) for run in args.runs for one in talked_on([row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends])]
    print(f"lines for the lamp that it talked on over: {len(found)}")
    # Each line once, by the first that let it sound.
    for cause, count in collections.Counter(one["causes"][0][0] if one["causes"] else "nothing" for _, one in found).most_common():
        print(f"  {cause}: {count}{', to be named to its owner' if count >= 3 and cause != 'nothing' else ''}")
    for run, one in found:
        print(f"\n{run}  {one['clock']}  they spoke for {one['spoke']:.1f} s: " + (", ".join(f"{cause} at {at:.2f}" for cause, at in one["causes"]) or "nothing"))
        print("  it sounded " + ", ".join(f"{start:.2f} to {stop:.2f}" for start, stop in one["spans"]))
        said = []
        for when, state in one["told"]:
            if not said or said[-1][1] != state:
                said.append((when, state))
        print("  told " + ", ".join(f"{when:.2f} {state}" for when, state in said[:16]))


if __name__ == "__main__":
    main()
