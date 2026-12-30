#!/usr/bin/env python3
"""Could "listened up to here, and no word" be told while a sound goes on? From `pai-hear`'s journal, its line `nothing read so far`.

    none_so_far.py JOURNAL...    text or .gz, of a build that writes the line
    none_so_far.py --test

For each live reading (at the pauses, in one piece): in how many lines a result with no word came by itself before the first word, how long
after the line began, how far it was behind the sound, and how long until the next. Lines with a word in the end are apart from those
without: in the first such a result is wrong, as it would have let an answer begin under somebody's words. Numbers alone.
The bars, set before it ran (30 Dec 2026): of lines whose sound lasts longer than 1.5 s, those without a word have
such a result within 1.5 s in 8 of 10; those with one have any before their first word in at most 1 of 20. Shorter ones are left out.
Only what came while the sound went on counts for either: in a pause (`p`) the voice is told today already.
"""
import gzip, re, sys

LINE = re.compile(r"line (\S+): nothing read so far: at the pauses (.*); in one piece (.*); of ([\d.]+) s$")
ONE = re.compile(r"(\d+)((?: [\d.]+/[\d.]+p?)*), (?:first word ([\d.]+)|no word)$")
WITHIN = 1.5


def read(rows):
    for row in rows:
        found = LINE.search(row.rstrip())
        if not found:
            continue
        ones = [ONE.match(part) for part in found.groups()[1:3]]
        if not all(ones):
            raise SystemExit(f"a line this can't read: {row.strip()}")
        # What is over sooner than the bar asks for says nothing.
        if float(found[4]) > WITHIN:
            yield [dict(many=int(one[1]), at=[tuple(map(float, x.split("/"))) for x in one[2].split() if x[-1] != "p"], paused=any(x[-1] == "p" for x in one[2].split()), word=one[3] and float(one[3])) for one in ones]


def at(values, share):
    values = sorted(values)
    return f"{values[min(len(values) - 1, int(share * len(values)))]:.2f}" if values else "-"


def table(lines):
    out = ["| reading | line | lines | with such a result | within 1.5 s | the first at, half | nine in ten | behind the sound, half | nine in ten | apart, half | only in a pause |",
           "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for index, name in enumerate(("at the pauses", "in one piece")):
        for word in (False, True):
            some = [line[index] for line in lines if any(one["word"] for one in line) == word]
            first = [one["at"][0][0] for one in some if one["at"]]
            behind = [there - to for one in some for there, to in one["at"]]
            apart = [b[0] - a[0] for one in some for a, b in zip(one["at"], one["at"][1:])]
            out.append(f"| {name} | {'with a word' if word else 'without one'} | {len(some)} | {len(first)} | {sum(x <= WITHIN for x in first)} | "
                       f"{at(first, .5)} | {at(first, .9)} | {at(behind, .5)} | {at(behind, .9)} | {at(apart, .5)} | {sum(one['paused'] and not one['at'] for one in some)} |")
    return "\n".join(out)


def test():
    rows = ["x pai-hear[1]: line a-line-1: nothing read so far: at the pauses 3 1.00/0.90 1.40/1.30p 2.00/1.70, no word; in one piece 1 1.40/1.30p, no word; of 3.10 s\n",
            "x pai-hear[1]: line a-line-2: nothing read so far: at the pauses 1 1.75/1.00, first word 2.00; in one piece 0, first word 1.90; of 4.00 s\n",
            "x pai-hear[1]: line a-line-3: nothing read so far: at the pauses 0, no word; in one piece 0, no word; of 0.90 s\n",
            "x pai-hear[1]: line a-line-2: read live, nova, 3 words\n"]
    lines = list(read(rows))
    assert len(lines) == 2 and lines[1][0]["word"] == 2 and lines[0][1] == dict(many=1, at=[], paused=True, word=None), lines
    got = table(lines).splitlines()
    assert got[2] == "| at the pauses | without one | 1 | 1 | 1 | 1.00 | 1.00 | 0.30 | 0.30 | 1.00 | 0 |", got[2]
    assert got[4] == "| in one piece | without one | 1 | 0 | 0 | - | - | - | - | - | 1 |", got[4]
    assert got[3] == "| at the pauses | with a word | 1 | 1 | 0 | 1.75 | 1.75 | 0.75 | 0.75 | - | 0 |", got[3]
    assert got[5].startswith("| in one piece | with a word | 1 | 0 | 0 |"), got[5]
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        lines = []
        for path in sys.argv[1:]:
            with (gzip.open if path.endswith(".gz") else open)(path, "rt", errors="replace") as journal:
                lines += read(journal)
        print(table(lines) if lines else "no such line in it: this build doesn't write it, or the lamp slept")
