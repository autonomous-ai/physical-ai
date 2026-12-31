#!/usr/bin/env python3
"""A voice gets its number (`hearing/line`'s `sound.voice`) when a second piece of it is heard (`numbers` in `pai-same-voice`'s `lately.rs`). In a call among others `pai-hear` asked for the newest 1.8 s over and over, and each of
these was a piece, too. 3311b823e8 asks for them no more, as their answer was a coin. How many voices got their number by such a piece, and would get it only at a later line?

    python3 -B -I numbered_by.py RUN...        folders with bus.jsonl(.gz)
    python3 -B -I numbered_by.py --test

A number is the moment its voice was first told apart, on the host's clock. "In a call among others": that moment lies between the first question "whose words are they" of a line and that line's end. The line's own voice can be
asked for in that time as well, so it's the most it can be. No model, no word, no number printed.
Bar, set on 1 January before any run: at most 1 of 10 of the lines that carry a number carry one of these: then nothing is lost that shows. More: it says how many lines would know their speaker later. Under 30 lines with a number: NOT COUNTED."""
import collections, contextlib, gzip, json, os, statistics, sys, tempfile


@contextlib.contextmanager
def opened(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        yield file


def lines_of(run):
    """(lines that carry a number, those whose number was made in a call among others, numbers, those of them)."""
    first, over, voice, offs = {}, {}, {}, []
    with opened(run, "bus.jsonl") as file:
        for text in file:
            if not any(topic in text[:60] for topic in ('"hearing/line"', '"hearing/turn"', '"call/verdict"')):
                continue
            row = json.loads(text)
            topic, at, body = row["t"], row["at"], row["b"]
            if topic == "call/verdict":
                if body.get("at_us"):
                    offs.append(at - body["at_us"] / 1_000)
            elif topic == "hearing/turn":
                if body.get("state") == "ended":
                    over.setdefault(body["line"], at)
            else:
                if body.get("since_name"):
                    first.setdefault(body["line"], at)
                if number := (body.get("sound") or {}).get("voice"):
                    voice[body["line"]] = number
    if not offs:
        return 0, 0, 0, 0
    off = statistics.median(offs)
    calls = [(since, over.get(line, since + 15_000)) for line, since in first.items()]
    made = {number: any(since <= number / 1_000 + off <= end for since, end in calls) for number in set(voice.values())}
    return len(voice), sum(made[number] for number in voice.values()), len(made), sum(made.values())


def report(runs, out=print):
    lines, late, numbers, made = map(sum, zip(*runs))
    out("| | all | by a piece in a call among others, at the most | of 100 |\n|---|---:|---:|---:|")
    for name, all_of, some in (("voices with a number", numbers, made), ("lines that carry one", lines, late)):
        out(f"| {name} | {all_of} | {some} | {100 * some / max(1, all_of):.0f} |")
    out("\n**" + (f"NOT COUNTED, {lines} lines" if lines < 30 else "nothing lost that shows" if 10 * late <= lines else f"MISSED: {late} lines could know their speaker later") + "**")


def test():
    start = 1_798_430_000_000
    with tempfile.TemporaryDirectory() as run:
        line = lambda at, name, number=None, since=False: {"t": "hearing/line", "at": start + at, "b": {"line": name, **({"since_name": True} if since else {}), **({"sound": {"voice": number}} if number else {})}}
        rows = [{"t": "call/verdict", "at": start, "b": {"at_us": 1_000_000}}, line(5_000, "a", since=True), {"t": "hearing/turn", "at": start + 9_000, "b": {"line": "a", "state": "ended"}},
                line(9_100, "a", 8_000_000), line(20_000, "b", 8_000_000), line(30_000, "c", 30_000_000), line(31_000, "d")]
        with open(os.path.join(run, "bus.jsonl"), "w") as file:
            file.write("\n".join(map(json.dumps, rows)) + "\n")
        got = lines_of(run)
    assert got == (3, 2, 2, 1), got
    for runs, wanted in (([(40, 4, 9, 1)], "nothing lost"), ([(40, 3, 9, 1), (10, 3, 2, 1)], "MISSED: 6"), ([(20, 0, 2, 0)], "NOT COUNTED, 20")):
        said = []
        report(runs, said.append)
        assert wanted in said[-1], said
    print("all as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:]:
        report([lines_of(run) for run in sys.argv[1:]])
    else:
        sys.exit(__doc__)
