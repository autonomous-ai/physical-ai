#!/usr/bin/env python3
"""Could "listened up to here, and no word" be told while a sound goes on? From `pai-hear`'s journal, its line `nothing read so far`.

    none_so_far.py JOURNAL...    plain, gzip or xz, of a build that writes the line
    none_so_far.py --test

For each live reading (at the pauses, in one piece): in how many lines a result with no word came by itself before the first word, how long
after the line began, how far it was behind the sound, and how long until the next. Lines with a word in the end are apart from those
without, by the count of words in the line's own end (`read live by …, 3 words`), as they may come only then; one whose words nobody knows is
left out, and so is a reading the line didn't have (`not there`). Such a result is true of a line with a word too, up to where that word begins (`from`); past it, it's wrong: an answer would have
begun under somebody's words. Of a reader that doesn't say where a word begins nobody can tell, and it counts nowhere. Numbers alone.
The bars, set before it ran (30 Dec 2026): of lines whose sound lasts longer than 1.5 s, those without a word have
such a result within 1.5 s in 8 of 10; of those with one at most 1 of 20 has any that went past where its first word begins. Shorter ones are left out.
Only what came while the sound went on counts for either: in a pause (`p`) the voice is told today already.
"""
import gzip, lzma, re, sys

LINE = re.compile(r"line (\S+): nothing read so far: at the pauses (.*); in one piece (.*); of ([\d.]+) s$")
END = re.compile(r"line (\S+): .* by \w+, (\d+) words, how sure ")
ONE = re.compile(r"not there$|(\d+)((?: [\d.]+/[\d.]+p?)*), (?:first word ([\d.]+) from ([\d.]+|-)|no word)$")
WITHIN = 1.5


def opened(path):
    """Told by its first bytes, not by its name; packed another way it ends the count."""
    with open(path, "rb") as file:
        first = file.read(6)
    packed = gzip.open if first[:2] == b"\x1f\x8b" else lzma.open if first == b"\xfd7zXZ\0" else None
    if not packed and (b"\0" in first or first[:3] == b"BZh" or first[:4] == b"\x28\xb5\x2f\xfd"):
        sys.exit(f"{path}: packed in a way this doesn't know: NOT COUNTED")
    return (packed or open)(path, "rt", errors="replace")


def read(rows):
    rows = list(rows)
    words = {end[1]: int(end[2]) for end in map(END.search, rows) if end}
    for row in rows:
        found = LINE.search(row.rstrip())
        if not found:
            continue
        ones = [ONE.match(part) for part in found.groups()[1:3]]
        if not all(ones):
            raise SystemExit(f"a line this can't read: {row.strip()}")
        # What is over sooner than the bar asks for says nothing.
        if float(found[4]) > WITHIN and found[1] in words:
            yield [dict(many=int(one[1]), at=[tuple(map(float, x.split("/"))) for x in one[2].split() if x[-1] != "p"], paused=any(x[-1] == "p" for x in one[2].split()), word=one[3] and float(one[3]), begins=float(one[4]) if one[4] and one[4] != "-" else None) if one[1] else None for one in ones], words[found[1]] > 0


def at(values, share):
    values = sorted(values)
    return f"{values[min(len(values) - 1, int(share * len(values)))]:.2f}" if values else "-"


def table(lines):
    out = ["| reading | line | lines | with such a result | within 1.5 s | the first at, half | nine in ten | behind the sound, half | nine in ten | apart, half | only in a pause | its word only at the end | past the first word's beginning |",
           "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"]
    for index, name in enumerate(("at the pauses", "in one piece")):
        for word in (False, True):
            some = [ones[index] for ones, had in lines if ones[index] and had == word]
            first = [one["at"][0][0] for one in some if one["at"]]
            behind = [there - to for one in some for there, to in one["at"]]
            apart = [b[0] - a[0] for one in some for a, b in zip(one["at"], one["at"][1:])]
            known = [one for one in some if one["begins"] is not None]
            wrong = f"{sum(any(to > one['begins'] for _, to in one['at']) for one in known)} of {len(known)}" if word else "-"
            out.append(f"| {name} | {'with a word' if word else 'without one'} | {len(some)} | {len(first)} | {sum(x <= WITHIN for x in first)} | "
                       f"{at(first, .5)} | {at(first, .9)} | {at(behind, .5)} | {at(behind, .9)} | {at(apart, .5)} | {sum(one['paused'] and not one['at'] for one in some)} | {sum(not one['word'] for one in some) if word else '-'} | {wrong} |")
    return "\n".join(out)


def test():
    said = lambda line, words: f"x pai-hear[1]: line {line}: read live by nova, {words} words, how sure not said\n"
    none = lambda line, rest: f"x pai-hear[1]: line {line}: nothing read so far: {rest}\n"
    rows = [none("a-line-1", "at the pauses 3 1.00/0.90 1.40/1.30p 2.00/1.70, no word; in one piece 1 1.40/1.30p, no word; of 3.10 s"), said("a-line-1", 0),
            none("a-line-2", "at the pauses 1 1.75/1.00, first word 2.00 from 1.20; in one piece 0, first word 1.90 from -; of 4.00 s"), said("a-line-2", 3),
            none("a-line-4", "at the pauses 1 1.75/1.00, first word 2.00 from 0.80; in one piece not there; of 4.00 s"), said("a-line-4", 1),
            none("a-line-5", "at the pauses 1 1.00/0.90, no word; in one piece not there; of 2.00 s"), said("a-line-5", 2),  # its words came only at the end
            none("a-line-6", "at the pauses 1 1.00/0.90, no word; in one piece not there; of 2.00 s"),
            "x pai-hear[1]: line a-line-6: broke off by nova, words not known\n",
            none("a-line-3", "at the pauses 0, no word; in one piece 0, no word; of 0.90 s"), said("a-line-3", 0)]
    lines = list(read(rows))
    assert [had for _, had in lines] == [False, True, True, True] and lines[2][0][1] is None, lines
    got = table(lines).splitlines()
    assert got[2] == "| at the pauses | without one | 1 | 1 | 1 | 1.00 | 1.00 | 0.30 | 0.30 | 1.00 | 0 | - | - |", got[2]
    assert got[3] == "| at the pauses | with a word | 3 | 3 | 1 | 1.75 | 1.75 | 0.75 | 0.75 | - | 0 | 1 | 1 of 2 |", got[3]
    assert got[4] == "| in one piece | without one | 1 | 0 | 0 | - | - | - | - | - | 1 | - | - |", got[4]
    assert got[5] == "| in one piece | with a word | 1 | 0 | 0 | - | - | - | - | - | 0 | 0 | 0 of 0 |", got[5]
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        lines = []
        for path in sys.argv[1:]:
            with opened(path) as journal:
                lines += read(journal)
        print(table(lines) if lines else "no such line in it: this build doesn't write it, or the lamp slept")
