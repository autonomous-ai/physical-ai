#!/usr/bin/env python3
"""A line that turns out to have no words: how soon does the ear say so, and what comes in between?

    python3 -B -I noises.py [--from HH:MM] [--to HH:MM] RUN...

RUN as in `ready_and_waits.py`. No model; counts, times and ids, no word of anybody's.

An answer that is ready waits while a line of somebody else's is open, until `hearing/turn` says that it has no words, or it is over and judged
(`desk.rs`). The ear reads such a line at each pause. If the pause is over by the time the reading is there, that it had no words isn't said
(`line.rs`, `Lines::wordless`, `since_us != until_us`), though it is as true as before. So of each line without words, from its first pause on:
  said in the pause      "no words" came while they paused
  only as it ended       it never came before: the line had to end first
and of the second how many had gone on again in between, so that a reading could have come too late for its pause.

What it means, written before the run. If of the lines without words that held an answer for over 0.5 s most were never told in a pause, and
most of these had gone on in between, that condition is the cause, and it goes: "no words so far" is said when it is known. If most had one pause
only, the reading itself is slow, and it is Hearing's to say why."""
import argparse, collections, datetime, importlib.util, os

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("ready", os.path.join(HERE, "ready_and_waits.py"))
R = importlib.util.module_from_spec(spec)
spec.loader.exec_module(R)
V, middle = R.V, R.middle


def lines(told):
    """Each line's steps on the lamp's clock: (at, state, whether it has words), as they changed, and whether it had any in the end."""
    steps, worded = collections.defaultdict(list), {}
    for at, topic, body in sorted(told, key=lambda one: one[0]):
        if topic == "hearing/turn":
            now = (body["state"], body.get("words"), body["since_us"])
            if not steps[body["line"]] or steps[body["line"]][-1][1:] != now:
                steps[body["line"]].append((at, *now))
        elif topic == "hearing/line" and body.get("final") and not body.get("again"):
            worded.setdefault(body["line"], (at, bool(body.get("words"))))
    return steps, worded


def look(steps, over):
    first = next((at for at, state, _, _ in steps if state == "pausing"), None)
    said = next((at for at, state, words, _ in steps if words is False and state != "ended"), None)
    ended = next((at for at, state, _, _ in steps if state == "ended"), over)
    known = said or next((at for at, state, words, _ in steps if words is False), over)
    pauses = len({since for _, state, _, since in steps if state == "pausing"})
    return {"first": first, "said": said, "ended": ended, "known": known, "pauses": pauses, "long": ended - steps[0][0]}


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    clock = lambda at, form="%H:%M": datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime(form)
    told = [row for run in args.runs for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends]
    steps, worded = lines(told)
    noises = {line: look(steps[line], at) for line, (at, words) in worded.items() if not words and steps.get(line) and not any(state == "goes_on" for _, state, _, _ in steps[line])}
    print(f"{len(worded)} lines over, {len(noises)} of them without a word")
    if not noises:
        return
    groups = {"said in a pause": [one for one in noises.values() if one["said"]], "only as it ended": [one for one in noises.values() if not one["said"]]}
    print("\n| that it has no words was | lines | with more than one pause | from its first pause until it was known, middle ms | nine in ten |\n|---|---:|---:|---:|---:|")
    for name, some in groups.items():
        took = [one["known"] - one["first"] for one in some if one["first"]]
        print(f"| {name} | {len(some)} | {sum(one['pauses'] > 1 for one in some)} | {middle(took):.0f} | {middle(took, 0.9):.0f} |")
    held = [one for one in R.read(told) if one and one["spent"]["not judged"] + one["spent"]["they talk"] > 500]
    print(f"\n{len(held)} answers that were ready stood still for over 0.5 s. What the line that held each did, from the moment the sound was there:")
    for one in sorted(held, key=lambda one: one["at"]):
        ready, heard = one["at"] - one["waits"], one["at"]
        there = [line for line, each in steps.items() if each[0][0] < heard and (worded.get(line, (each[-1][0],))[0]) > ready and line not in one["its"]]
        print(f"\n{clock(heard, '%H:%M:%S')}  stood {one['waits']:.0f} ms")
        for line in there[-3:]:
            what = "no words" if line in noises else "a voice there already" if any(state == "goes_on" for _, state, _, _ in steps[line]) else "words" if worded.get(line, (0, None))[1] else "never over"
            print(f"  {line[-9:]} ({what}): " + " · ".join(f"{(at - ready) / 1000:+.1f} {state}" + ("" if words is None else " words" if words else " NO WORDS") for at, state, words, _ in steps[line] if at > ready - 4000 and at < heard + 1500)[:420])


if __name__ == "__main__":
    main()
