#!/usr/bin/env python3
"""How long after their last sound is somebody told as finished, and what holds it up? By the mind's journal alone.

    python3 -B -I finished.py [--from HH:MM] [--to HH:MM] FILE...      FILE: `journalctl -o short-unix` (or short-iso-precise) of pai-mind, also .gz
    python3 -B -I finished.py --test

It prints counts and times: no word anybody said, no name, no line's id.

At each pause the mind asks its model whether they have finished, and writes when it asked and how long that took. The model's door writes of the same ask
when its answer's head came and when its first word did. The parts, each from the end of the one before:
  the ear     their last word -> the mind asks: the silence taken for a pause, and the words read
  the way     -> the answer's head: the way there and back, and the wait for the model to take it
  the model   -> its first word
  the tail    -> the mind has the answer. It takes a word for whole once something stands behind it, or the answer is over
Only a line's last answer counts, and only a yes. `for the lamp`: of these lines, those settled as called.
`occasions`: ten lines of one talk are one (the PM's ruling, #13165 8202193815). A new one begins where no such line had ended for a minute, as Stage, Mirror PM and Bus have it."""
import argparse, collections, datetime, gzip, re, sys, tempfile

ZONE = datetime.timezone(datetime.timedelta(hours=7))
SAID = re.compile(r"pai-call: line (\S+), quiet for (\d+) ms, finished: (\w+) \(asked, (\d+) ms\)")
ASK = re.compile(r"pai-mind: an ask: whether they have finished, .*?; headers at (\d+) ms, begun at (\d+) ms")
CALLED = re.compile(r"pai-call: line (\S+) settled: called by")
PARTS = ("the ear", "the way", "the model", "the tail")
# The two lines of one ask are written this close to each other: the longest its stream is read on after the word.
NEAR_MS = 2_000
# Two answers are of one silence if their last word was the same: told to the millisecond, by two clocks of the journal.
SAME_MS = 150
OCCASION_MS = 60_000


def rows(names):
    """Each row of the journal once: a day is copied away in pieces that overlap, as the lamp itself keeps an hour or three."""
    names, had = list(dict.fromkeys(names)), set()
    for name in names:
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            for text in file:
                if "pai-" not in text or text in had:
                    continue
                if len(names) > 1:
                    had.add(text)
                head = text.split(" ", 1)[0]
                try:
                    yield (float(head) if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(head).timestamp()) * 1000, text
                except ValueError:
                    continue


def lay_out(told):
    said, asks, called = [], [], set()
    for at, text in told:
        if found := SAID.search(text):
            line, quiet, word, took = found.groups()
            said.append({"at": at, "line": line, "quiet": int(quiet), "yes": word == "Yes", "took": int(took)})
        elif found := ASK.search(text):
            head, begun = map(int, found.groups())
            asks.append([at, head, begun])
        elif found := CALLED.search(text):
            called.add(found[1])
    pauses, last = collections.Counter(), {}
    for one in said:
        pauses[one["line"]] += 1
        # Of the asks written near it, the one that began when it did: its first word lies before the mind's, and before its own end.
        fits = [ask for ask in asks if abs(ask[0] - one["at"]) <= NEAR_MS and ask[2] <= one["took"] + 2]
        if fits:
            ask = min(fits, key=lambda ask: one["took"] - ask[2] + abs(ask[0] - one["at"]))
            asks.remove(ask)
            one["parts"] = (one["quiet"], ask[1], ask[2] - ask[1], max(one["took"] - ask[2], 0))
        before, word = last.get(one["line"]), one["at"] - one["took"] - one["quiet"]
        same = before is not None and abs(before["word"] - word) <= SAME_MS
        # What it said of this silence before: how often, and how long it had lasted at the first of them.
        one["word"], one["noes"] = word, (before["noes"] + (not before["yes"]) if same else 0)
        one["first"] = before["first"] if same else one["quiet"] + one["took"]
        last[one["line"]] = one
    out = [{**one, "all": one["quiet"] + one["took"], "pauses": pauses[line], "called": line in called} for line, one in last.items() if one["yes"]]
    return out, len(said), len(said) - sum("parts" in one for one in said)


def at(values, of):
    values = sorted(values)
    return values[min(int(len(values) * of), len(values) - 1)] if values else 0


def occasions(ends, of=None):
    """On how many occasions `ends` lie. Those are parted by all lines, `of`, where `ends` is only some of them: every fourth line of one long talk is no occasion of its own."""
    every, their, n = sorted(ends if of is None else of), {}, 0
    for at_, before in zip(every, [None] + every):
        n += before is None or at_ - before >= OCCASION_MS
        their[at_] = n
    return len({their[end] for end in ends})


def tell(name, some):
    if not some:
        return [f"## {name}: none", ""]
    out = [f"## {name}: {len(some)} lines on {occasions([one['at'] for one in some])} occasions, told as finished after {at([one['all'] for one in some], .5)} ms in the middle, {at([one['all'] for one in some], .9)} at nine in ten",
           f"asked once: {sum(one['pauses'] == 1 for one in some)}, more than once: {sum(one['pauses'] > 1 for one in some)}; within 700 ms {sum(one['all'] <= 700 for one in some)}, over 1,200 ms {sum(one['all'] > 1200 for one in some)}", ""]
    for noes, which in (("yes at once in its last silence", [one for one in some if not one["noes"]]), ("another answer first, in the same silence", [one for one in some if one["noes"]])):
        if which:
            out.append(f"{noes}: {len(which)}, told after {at([one['all'] for one in which], .5)} ms in the middle, {at([one['all'] for one in which], .9)} at nine in ten"
                       + (f"; the first answer after {at([one['first'] for one in which], .5)}; so many before the yes: {dict(sorted(collections.Counter(one['noes'] for one in which).items()))}" if which[0]["noes"] else ""))
    out.append("")
    split = [one for one in some if "parts" in one]
    if split:
        out += [f"| of the {len(split)} whose ask was found, ms | the middle | nine in ten | the most | told after, without it: the middle | nine in ten |", "|---|---:|---:|---:|---:|---:|"]
        for n, part in enumerate(PARTS):
            ms, rest = [one["parts"][n] for one in split], [one["all"] - one["parts"][n] for one in split]
            out.append(f"| {part} | {at(ms, .5)} | {at(ms, .9)} | {max(ms)} | {at(rest, .5)} | {at(rest, .9)} |")
    return out + [""]


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("files", nargs="+")
    args = asks.parse_args(argv)
    clock = lambda ms: datetime.datetime.fromtimestamp(ms / 1000, ZONE).strftime("%H:%M")
    some, answers, alone = lay_out(sorted((row for row in rows(args.files) if args.begins <= clock(row[0]) < args.ends), key=lambda row: row[0]))
    print(f"{answers} answers of the model at a pause, {alone} of them without a line of its door\n")
    for name, which in (("for the lamp", [one for one in some if one["called"]]), ("every line", some)):
        print("\n".join(tell(name, which)))


def test():
    base = 1_798_000_000.0
    row = lambda ms, text: ((base * 1000 + ms), text)
    ask = lambda ms, head, begun: row(ms, f"x pai-mind: an ask: whether they have finished, told 900 bytes, functions 0, lines 300; 400 tokens; headers at {head} ms, begun at {begun} ms")
    said = lambda ms, line, quiet, word, took: row(ms, f"x pai-call: line {line}, quiet for {quiet} ms, finished: {word} (asked, {took} ms)")
    told = [ask(1000, 170, 300), said(1001, "a", 450, "Yes", 480), row(1500, "x pai-call: line a settled: called by Name after 3 ms (best hearing none)"),
            said(5000, "b", 400, "No", 400), ask(5001, 100, 390), said(6000, "b", 900, "Yes", 350), ask(6200, 150, 340),
            said(9000, "c", 400, "No", 300), said(12000, "d", 500, "Yes", 900),
            row(12001, "x pai-mind: an ask: who a line is for, told 1 bytes, functions 0, lines 1; 4 tokens; headers at 10 ms, begun at 20 ms")]
    some, answers, alone = lay_out(told)
    got = {one["line"]: (one["all"], one["pauses"], one["called"], one.get("parts")) for one in some}
    assert got == {"a": (930, 1, True, (450, 170, 130, 180)), "b": (1250, 2, False, (900, 150, 190, 10)), "d": (1400, 1, False, None)}, got
    assert (answers, alone) == (5, 2), (answers, alone)
    assert {one["line"]: (one["noes"], one["first"]) for one in some} == {"a": (0, 930), "b": (0, 1250), "d": (0, 1400)}
    twice, _, _ = lay_out([said(5000, "b", 400, "No", 400), said(5450, "b", 850, "Yes", 400)])
    assert [(one["noes"], one["first"], one["all"]) for one in twice] == [(1, 800, 1250)], twice
    text = "\n".join(tell("every line", some))
    assert occasions([0, 120_000], range(0, 180_000, 30_000)) == 1 and occasions([0, 120_000], [0, 30_000, 120_000]) == 2
    assert occasions([]) == 0 and occasions([0, 59_000, 118_000]) == 1 and occasions([200_000, 0, 60_000]) == 3
    assert "3 lines on 1 occasions" in text and "| the tail | 180 |" in text, text
    with tempfile.TemporaryDirectory() as folder:
        written = [f"{base + n:.6f} lamp pai-mind[7]: pai-call: line {n}, quiet for 400 ms, finished: Yes (asked, 300 ms)\n" for n in range(6)]
        for name, some_ in (("a", written[:4]), ("b", written[2:])):
            with open(f"{folder}/{name}", "w") as out:
                out.writelines(some_)
        assert [text for _, text in rows([f"{folder}/a", f"{folder}/b", f"{folder}/a"])] == written
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
