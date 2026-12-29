#!/usr/bin/env python3
"""Somebody spoke to the lamp while it was talking, and it talked on over them. Did it never fall silent, or did it go on too soon, and at whose word?

    python3 -B -I talked_on.py [--from HH:MM] [--to HH:MM] RUN...

RUN as voice_among_people.py reads it, with act/progress, call/pause, call/verdict, hearing/line, hearing/turn, mind/decision, speaker/played, voice/saying. The answers are those of `by_kind.py` with "talked
on over whoever spoke to it"; the line is each that began over them and was judged to be for the lamp. For each it prints when the voice stood still and went on, against the line's beginning, and
what stood of that line as it went on. The voice goes by what was said until it's taken back (`desk.rs`, `to_others`, `wordless`), so a pause told once more behind a verdict changes nothing. It
goes by each beginning from half a second behind the line's on, as the row does: what sounds before is the voice falling silent. Clocks, seconds and states: no word, no name.

  never silent        it sounded on for half a second and more behind the line's beginning, without a silence of 0.1 s
  "not for you"       the mind had said of its words so far that they're for somebody else (`call/pause`, `to_others`), and in the end it was for the lamp. A verdict lets nothing go on while
                      the line is open
  "no word"           the ear had said that there's no word in it so far, and in the end there were
  both                both stood
  it had ended        neither, and the line was told as over, so whoever spoke had made a pause as long as an end
  another line        none of these, and the last told by the ear was of another line: the voice keeps the newest alone (`desk.rs`, `talks`), and whoever still speaks is forgotten
  nothing             none of these

Set before any run: a cause with three or more of them is named to its owner. With fewer it's a list of single cases, and nothing is built."""
import argparse, bisect, collections, datetime, importlib.util, os, statistics

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("by_kind", os.path.join(HERE, "by_kind.py"))
K = importlib.util.module_from_spec(spec)
spec.loader.exec_module(K)
V = K.V
V.TOPICS = (*V.TOPICS, "call/pause")
STILL = 100_000


def talked_on(told):
    wrong = {case["clock"] for case in K.cases(told) if "talked on over whoever spoke to it" in case["wrong"]}
    says, _, words_of, verdicts, of = V.read(told)
    began, over = K.began_over(of["hearing/turn"])
    clock = sorted((at, at * 1000 - body["at_us"]) for at, body in of["act/progress"] if body.get("at_us"))
    times = [at for at, _ in clock]

    def lamp(at):
        here = bisect.bisect(times, at)
        return at * 1000 - statistics.median([one for _, one in clock[max(0, here - 10):here + 10]] or [0])

    def stood(line, at):
        """What let the voice go on at `at`, by all that was told of the line until then."""
        others = no_word = ended = False
        for when, what, state in sorted(events[line], key=lambda event: event[0]):
            if when > at:
                break
            if state == "judged for it":
                others = no_word = False
            elif state in ("so far for others", "so far not for others"):
                others = state == "so far for others"
            elif state != "judged not for it":
                no_word = what is False or no_word and what is not True
                ended = state == "ended"
        return "both" if others and no_word else '"not for you"' if others else '"no word"' if no_word else "it had ended" if ended else "another line" if newest(at) not in (None, line) else "nothing"

    turns = sorted((lamp(at), body["line"]) for at, body in of["hearing/turn"])
    told_at = [at for at, _ in turns]

    def newest(at):
        here = bisect.bisect(told_at, at)
        return turns[here - 1][1] if here else None

    # What was told of each line, by when it was told and not by since when it was so: the voice can go by nothing earlier.
    events = collections.defaultdict(list)
    for at, body in of["hearing/turn"]:
        events[body["line"]].append((lamp(at), body.get("words"), body["state"]))
    for at, body in of["call/verdict"]:
        if body.get("line"):
            events[body["line"]].append((body.get("at_us") or lamp(at), None, "judged for it" if body["called"]["open"] else "judged not for it"))
    for at, body in of["call/pause"]:
        if body.get("to_others") is not None:
            events[body["line"]].append((body.get("at_us") or lamp(at), None, "so far for others" if body["to_others"] else "so far not for others"))
    for one in says:
        if one["clock"] not in wrong or one["kind"] != "an answer":
            continue
        for line, since in began.items():
            if line in one["answers"] or not one["begins"] < since < one["ends"] + 150_000 or not words_of.get(line) or not verdicts.get(line):
                continue
            end = over.get(line, one["ends"])
            # It stands still where no piece is played: soft between two words it sounds on, and so it does where the record lost a piece (`silence`).
            whole, spans = [], []
            for parts in one["asks"]:
                played = sorted((part for part in parts if part["end_us"] > since and part["to"] > part["from"]), key=lambda part: part["start_us"])
                for n, part in enumerate(played):
                    if n and K.silence(played[n - 1], part) < STILL:
                        whole[-1][1] = max(whole[-1][1], part["end_us"])
                    else:
                        whole.append([part["start_us"], part["end_us"]])
            for start, stop in sorted(whole):
                if spans and start - spans[-1][1] < STILL:
                    spans[-1][1] = max(spans[-1][1], stop)
                else:
                    spans.append([start, stop])
            again = [start for start, _ in spans if since + K.SILENT <= start < end]
            causes = []
            if spans and spans[0][0] <= since + STILL and spans[0][1] >= since + K.SILENT:
                causes.append(("never silent", (spans[0][1] - since) / V.S))
            causes += [(stood(line, start), (start - since) / V.S) for start in again]
            yield {"clock": one["clock"], "causes": causes, "spoke": (end - since) / V.S, "spans": [((max(start, since) - since) / V.S, (stop - since) / V.S) for start, stop in spans if start < end],
                   "told": [((when - since) / V.S, state + {True: ", with words", False: ", no word"}.get(words, "")) for when, words, state in sorted(events[line], key=lambda event: event[0])]}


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
