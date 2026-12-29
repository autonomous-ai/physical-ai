"""A call among others that stood open to its end: why was nobody asked again whose the words are? By `pai-hear`'s own journal. (#13122, ten, 29 Dec: 19.7 s
open, asked once at 2.2 s and never again; three holes by the code, and which of them it was the day's build didn't write.)

  why_not_asked.py JOURNAL ... [--open 3] [--from HH:MM:SS] [--to HH:MM:SS]     text of the journal, packed or not

The line is in builds from `3a7049e278` on (`bdf4432363` has it, `9f9ff6e4af` has not: none in there says nothing). It is told for each such call as it ends:
`line ID, called among others: asked whose words N times, last S s before its end[, no answer yet]; R results since, the newest S s before its end, …`

  a  the last question had its answer, and the better reader told nothing after it
  b  the question never had an answer
  c  answered, and results came behind the question, and none of them asked again
  never asked, though the reader had told something
Taken for one of these only where the last question (or, never asked, the line's newest result) lay `--open` seconds and more before the end; the others were
asked just before it, as it should be. No word of anybody's is in that journal line. Which words came with a result it can't say: a `c` may be a result with nothing new.
"""
import collections, gzip, re, sys

LINE = re.compile(r"(\d\d:\d\d:\d\d).*?line (\S+), called among others: asked whose words (\d+) times, last (never|[\d.]+ s before its end)(, no answer yet)?; "
                  r"(\d+) results since, the newest ([\d.]+) s before its end, (\d+) words, (\d+) from the name on, (-?[\d.]+) s behind the sound")
KINDS = {"a": "answered, and the reader told nothing more", "b": "the question had no answer", "c": "results came, and none asked again", "never": "never asked", "-": "asked just before its end"}


def lines(paths):
    for path in paths:
        with (gzip.open if path.endswith("gz") else open)(path, "rt", errors="replace") as stream:
            for text in stream:
                if found := LINE.search(text):
                    clock, line, asked, last, unanswered, since, newest, words, named, behind = found.groups()
                    yield dict(clock=clock, line=line, asked=int(asked), last=None if last == "never" else float(last.split()[0]), unanswered=bool(unanswered), since=int(since),
                               newest=float(newest), words=int(words), named=int(named), behind=float(behind))
                elif "called among others: asked" in text:
                    raise SystemExit("a line of its kind that this script can't read: the build writes it otherwise")


def kind(one, open_s):
    if one["last"] is None:
        return "never" if one["newest"] >= open_s else "-"
    if one["last"] < open_s:
        return "-"
    return "b" if one["unanswered"] else "c" if one["since"] else "a"


def main(arguments):
    paths, take, given = [], None, {"--open": "3", "--from": "00:00:00", "--to": "24:00:00"}
    for a in arguments:
        if take:
            given[take], take = a, None
        elif a in given:
            take = a
        else:
            paths.append(a)
    # The same line can stand in two journals.
    found = {(one["line"], one["clock"]): one for one in lines(paths) if given["--from"] <= one["clock"] < given["--to"]}.values()
    if not found:
        raise SystemExit("no call among others stood open to its end, or the build doesn't write it (from 3a7049e278 on): it proves nothing")
    kinds = [(kind(one, float(given["--open"])), one) for one in sorted(found, key=lambda one: one["clock"])]
    count = collections.Counter(k for k, _ in kinds)
    print(f"{len(kinds)} calls among others stood open to their end\n\n| | what | lines |\n|---|---|---:|")
    for k, what in KINDS.items():
        print(f"| {k} | {what} | {count[k]} |")
    print("\n| line | its end | | asked | last asked before the end, s | results since | the newest before the end, s | words from the name on | behind the sound, s |\n|---|---|---|---:|---:|---:|---:|---:|---:|")
    for k, one in kinds:
        print(f"| …{one['line'][-9:]} | {one['clock']} | {k} | {one['asked']} | {'-' if one['last'] is None else one['last']} | {one['since']} | {one['newest']} | {one['named']} of {one['words']} | {one['behind']} |")


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
