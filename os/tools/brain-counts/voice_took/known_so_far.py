#!/usr/bin/env python3
"""While somebody still speaks, `pai-mind` asks its talk's model whether the words so far are for the lamp. A no is told to nobody. What if the voice heard it?

    python3 -B -I known_so_far.py --journal PAI-MIND.txt... [--from HH:MM] [--to HH:MM] RUN...

RUN as in `which_lines.py`. The journal with its times as seconds since 1970, or as an ISO time: `line …, 7 words so far, seems for the lamp: false (asked, 412 ms)`. No model;
counts, times and ids, no word of anybody's.

`pai-speak` lets an answer go on over people the mind has talking to somebody else (`CallPause::to_others`), but is told so only at a pause. Reckoned here: it's told at the
first no of the words so far. The journal's no is wider than what would be told: "to nobody" and "my own voice" stand there as a no as well. So both what it saves and the harm are
at most this.

The bars, written before any run (29 Dec, 13:25):
  worth building   a quarter of the answers that are now heard over a second after the ask no longer are, of 12 at least
  harmless         of the lines for the lamp in the end, at most 1 in 20 had a no while they were still said, of 40 at least; a line that called it by its name aside, as
                   the voice waits for that one whatever is said of its words"""
import argparse, datetime, importlib.util, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("which", os.path.join(HERE, "which_lines.py"))
W = importlib.util.module_from_spec(spec)
spec.loader.exec_module(W)
V, NEVER = W.V, W.NEVER
SO_FAR = re.compile(r"line (\S+), (\d+) words so far, seems for the lamp: (true|false)")
WHEN = re.compile(r"(?:(\d{10}\.\d+)|(\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d(?:[.,]\d+)?(?:[+-]\d\d:?\d\d)?)) ")


def said_so_far(texts):
    """Of each line what the model said of its words so far: (ms, for the lamp, how many words), as it came. And how many such rows had no time."""
    said, timeless = {}, 0
    for text in texts:
        found = SO_FAR.search(text)
        if not found:
            continue
        when = WHEN.match(text)
        if not when:
            timeless += 1
            continue
        if when[1]:
            at = float(when[1]) * 1000
        else:
            one = re.sub(r"([+-]\d\d)(\d\d)$", r"\1:\2", when[2].replace(",", "."))
            moment = datetime.datetime.fromisoformat(one)
            at = (moment if moment.tzinfo else moment.replace(tzinfo=V.ZONE)).timestamp() * 1000
        said.setdefault(found[1], []).append((at, found[3] == "true", int(found[2])))
    return said, timeless


def tell(told, said, say=print):
    lines, found = W.look(told)
    if not found:
        say("no answer in it")
        return None
    no = {line: next((at for at, yes, _ in rows if not yes), NEVER) for line, rows in said.items()}
    by_name = {body["line"] for _, topic, body in told if topic == "call/verdict" and body.get("line") and body["called"].get("why") == "name"}
    ours = lambda line: NEVER if line in by_name else no.get(line, NEVER)
    held = [one for one in found if one["late"]["what was"] > 1000]
    then = {}
    for one in held:
        then[one["id"]] = min(one["at"], W.heard_by(lines, one["ready"], one["holders"], ours)) - one["ready"] + one["maker"]
    saved = sum(one["late"]["what was"] - then[one["id"]] for one in held)
    say(f"{len(found)} answers, {len(held)} of them heard over a second after the ask; asked so far were {len(said)} lines, {sum(at < NEVER for at in no.values())} with a no")
    say(f"told at the first no: {sum(ms <= 1000 for ms in then.values())} of the {len(held)} are heard within a second, and {saved / 1000:.1f} of their {sum(one['late']['what was'] for one in held) / 1000:.1f} s fall away\n")
    for one in held:
        clock = datetime.datetime.fromtimestamp(one["at"] / 1000, V.ZONE).strftime("%H:%M:%S")
        of = lambda line: "by its name" if line in by_name else "not asked" if line not in said else "never a no" if no[line] == NEVER else f"a no {(no[line] - one['ready']) / 1000:+.1f} s"
        say(f"  {clock}  {one['late']['what was']:.0f} -> {then[one['id']]:.0f} ms: " + ", ".join(f"{line[-9:]} {of(line)}" for line in one["holders"]))
    # The harm.
    theirs = [line for line, is_open in lines.open.items() if is_open and line not in lines.typed and line in lines.began and line not in by_name]
    asked = [line for line in theirs if line in said]
    wrong = [line for line in asked if no[line] < lines.judged[line]]
    turned = [line for line in wrong if any(yes and at > no[line] for at, yes, _ in said[line])]
    say(f"\nthe harm: {len(theirs)} lines for the lamp that didn't call it by name, {len(asked)} of them asked about as they were said; a no among these {len(wrong)}, and a yes behind it {len(turned)}")
    others = [line for line, is_open in lines.open.items() if not is_open and line in said]
    say(f"beside it: {len(others)} lines for somebody else asked about, a no in {sum(no[line] < NEVER for line in others)}, a yes in {sum(any(yes for _, yes, _ in said[line]) for line in others)}")
    return len(held), sum(ms <= 1000 for ms in then.values()), len(theirs), len(wrong)


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", required=True)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("runs", nargs="+")
    args = asks.parse_args()
    said, timeless = said_so_far(text for name in args.journal for text in open(name, encoding="utf-8", errors="replace"))
    if not said:
        raise SystemExit(f"the journal has no word of a line so far with a time it can be read by ({timeless} without one): this says nothing")
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    tell([row for run in args.runs for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends], said)


if __name__ == "__main__":
    main()
