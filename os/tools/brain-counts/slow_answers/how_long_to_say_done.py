#!/usr/bin/env python3
"""Somebody pauses, and the mind asks its model one word: have they finished? How long does that word take, and is it what holds the slow ones?

    python3 -B how_long_to_say_done.py [--held FILE] JOURNAL...       JOURNAL as slow.py reads it; no model, no word anybody said
    python3 -B how_long_to_say_done.py --test

--held: the print of why_still_open.py with --ids (Hearing, #13270, 8241509938). Of 64 long line ends 24 were longest at "asked, no answer yet", some 1.0 s; the others have 0.3 s there.
Read are the journal's own lines, "pai-call: line L, quiet for Q ms, finished: Yes|No|NotKnown (asked, T ms)". Q is the silence as it was asked, T until the word was there: both by one clock.
A question that was dropped since they spoke on leaves no such line, so T is of those that were answered.
Bar, set before any run, for "asked": of the held lines whose longest part it is, T is 0.7 s and more at the last silence's first answer in half and more: then it's the model's own time, and the piece is a second one asked beside it or a nearer one, Builder 4's to say.
In fewer: it was asked too late, and the piece is when it is asked. Under 15 of them found in the journal: no verdict."""
import argparse
import collections
import re
import sys
import tempfile

import slow

SAID = re.compile(r"pai-call: line (\S+), quiet for (\d+) ms, finished: (\w+) \(asked, (\d+) ms\)")
OTHERWISE = {"the judge's own model was asked instead": re.compile(r"pai-call: line \S+ at a pause: .*the judge's own model is asked"), "no answer": re.compile(r"pai-call: line \S+ at a pause: no answer")}
HELD = re.compile(r"^(\S+-line-\d+) ([\d.]+) s: (.+)$")
PART = re.compile(r"(they went on|the words|asked|\"not finished\"|by its sound) ([\d.]+)")
LONG_MS = 700


def read(names):
    said, other = [], collections.Counter()
    for name in names:
        with slow.opened(name) as file:
            for text in file:
                if found := SAID.search(text):
                    said.append((found[1], int(found[2]), found[3], int(found[4])))
                for what, sign in OTHERWISE.items():
                    other[what] += sign.search(text) is not None
    if not said:
        sys.exit("not one answer to 'have they finished?' in it")
    return said, other


def silences(said):
    """By line its silences, each the answers in the order given. A silence that is shorter than the one before began anew."""
    lines = collections.defaultdict(list)
    for line, quiet, answer, took in said:
        some = lines[line]
        if not some or quiet <= some[-1][-1][0]:
            some.append([])
        some[-1].append((quiet, answer, took))
    return lines


def held(text):
    out = {}
    for row in text.splitlines():
        if found := HELD.match(row):
            parts = {what: float(s) for what, s in PART.findall(found[3])}
            out[found[1]] = max(parts, key=parts.get)
    return out


def row(name, some):
    took = [ms for *_, ms in some]
    return f"| {name} | {len(took)} | {slow.middle(took)} | {slow.middle(took, 0.9)} | {max(took, default=0)} | {sum(ms >= LONG_MS for ms in took)} |"


def report(said, other, longest=None):
    lines = silences(said)
    out = ["| have they finished? | answers | ms, the middle | nine in ten | the longest | 0.7 s and more |", "|---|---:|---:|---:|---:|---:|", row("all", said)]
    out += [row(f"said {what}", [one for one in said if one[2] == what]) for what in ("Yes", "No", "NotKnown")]
    first = [silence[0] for some in lines.values() for silence in some]
    again = [one for some in lines.values() for silence in some for one in silence[1:]]
    out += [row("the first in a silence", first), row("asked again in the same silence", again), "", "; ".join(f"{what}: {n}" for what, n in other.items()), ""]
    if longest is None:
        return out
    out += ["| longest part of the held line | lines | in the journal | silence as asked, the middle, ms | the word took, the middle, ms | 0.7 s and more |", "|---|---:|---:|---:|---:|---:|"]
    verdict = "no verdict: too few of them in the journal"
    for part in sorted(set(longest.values())):
        names = [line for line, what in longest.items() if what == part]
        last = [lines[line][-1][0] for line in names if line in lines]
        long = sum(took >= LONG_MS for *_, took in last)
        out.append(f"| {part} | {len(names)} | {len(last)} | {slow.middle([quiet for quiet, *_ in last])} | {slow.middle([took for *_, took in last])} | {long} |")
        if part == "asked" and len(last) >= 15:
            verdict = "the model's own time" if long * 2 >= len(last) else "asked too late, and not answered too slowly"
    return [*out, "", f"**\"asked\": {verdict}**"]


def test():
    text = "".join(f"1.0 lamp pai-mind[1]: pai-call: line {line}, quiet for {quiet} ms, finished: {answer} (asked, {took} ms), by the sound 80 of 100\n"
                   for line, quiet, answer, took in [("a-line-1", 220, "No", 300), ("a-line-1", 800, "Yes", 310), ("a-line-2", 230, "No", 300), ("a-line-2", 900, "No", 250), ("a-line-2", 210, "Yes", 1_200)])
    with tempfile.NamedTemporaryFile("w", suffix=".txt") as file:
        file.write(text + "1.0 lamp pai-mind[1]: pai-call: line a-line-3 at a pause: no answer (late)\n")
        file.flush()
        said, other = read([file.name])
    assert len(said) == 5 and other["no answer"] == 1
    assert [len(silence) for silence in silences(said)["a-line-2"]] == [2, 1]
    print_of = lambda n, part="asked 1.1": "\n".join(f"b-line-{i} 1.6 s: the words 0.5 · {part}" for i in range(n)) + "\nc-line-1 7.1 s: the words 0.5 · asked 0.3 · \"not finished\" 6.3\n64 lines, the wait"
    assert collections.Counter(held(print_of(3)).values()) == {"asked": 3, '"not finished"': 1}
    of = lambda took, n=20: report([(f"b-line-{i}", 220, "Yes", took) for i in range(n)], other, held(print_of(n)))[-1]
    assert "own time" in of(900) and "too late" in of(300) and "no verdict" in of(900, 14)
    assert "| all | 5 | 300 | 1200 | 1200 | 1 |" in report(said, other)
    print("ok")


def main(argv):
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--held")
    asks.add_argument("journals", nargs="+")
    args = asks.parse_args(argv)
    longest = None
    if args.held:
        with open(args.held) as file:
            longest = held(file.read())
        if not longest:
            sys.exit(f"{args.held}: not one line with its parts in it; was it printed with --ids?")
    print("\n".join(report(*read(args.journals), longest)))


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:])
