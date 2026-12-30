"""A call among others that stood open to its end: why was nobody asked again whose the words are? By `pai-hear`'s own journal. (#13122, ten, 29 Dec: 19.7 s
open, asked once at 2.2 s and never again; three holes by the code, and which of them it was the day's build didn't write.)

  why_not_asked.py JOURNAL ... [--bus RUN] [--open 3] [--from HH:MM:SS] [--to HH:MM:SS] [--without-the-other-lamp]     text of the journal, packed or not; RUN: a list's
                                                                                 folder or a day's, with `hearing/line call/pause`

The line is in builds from `3a7049e278` on (`bdf4432363` has it, `9f9ff6e4af` has not: none in there says nothing). It is told for each such call as it ends:
`line ID, called among others: asked whose words N times, last S s before its end[, no answer yet]; R results since, the newest S s before its end, …`

  a  the last question had its answer, and the better reader told nothing after it
  b  the question never had an answer
  d  the answer was "all of it theirs", and the line went on all the same. `pai-hear` keeps such an answer until somebody else speaks, and until then
     the journal's line says "no answer yet" of it too (`Asked::all_from`). Only the bus tells it from b (`call/pause` with `theirs`); without it they stand as one.
     An answer that came once the line was over is none here: it came too late, and that is b (line 206 beside the television, 29 Dec, half a second)
  c  answered, and results came behind the question, and none of them asked again
  never asked, though the reader had told something
Taken for one of these only where the last question (or, never asked, the line's newest result) lay `--open` seconds and more before the end; the others were
asked just before it, as it should be, or never, and the reader's newest had come just before it (`soon`: nothing had stood open for long). No word of anybody's is in that journal line. Which words came with a result it can't say: a `c` may be a result with nothing new.
"""
import collections, datetime, gzip, os, re, sys

from live_or_whole import rows_of
from other_lamp import its_lines
from words_right import cases

LINE = re.compile(r"line (\S+), called among others: asked whose words (\d+) times, last (never|[\d.]+ s before its end)(, no answer yet)?; "
                  r"(\d+) results since, the newest ([\d.]+) s before its end, (\d+) words, (\d+) from the name on, (-?[\d.]+) s behind the sound")
CLOCK = re.compile(r"(?<!\d)(\d\d:\d\d:\d\d)(?!\d)")
SECONDS = re.compile(r"(?<!\d)(1[789]\d{8})(?:[.,]?\d{3,6})?(?!\d)")
ZONE = datetime.timezone(datetime.timedelta(hours=7))
KINDS = {"a": "answered, and the reader told nothing more", "b": "the question had no answer by its end", "b or d": "no answer, or \"all theirs\": not told apart without the bus", "d": "answered \"all theirs\", and the line went on", "c": "results came, and none asked again", "never": "never asked", "soon": "never asked, and the reader had told something only just before its end", "-": "asked just before its end"}


def clock_of(text):
    """When a journal's line was written, by its own clock or by its seconds since 1970, plain or as JSON; none where it says neither."""
    if found := CLOCK.search(text):
        return found[1]
    if found := SECONDS.search(text):
        return f"{datetime.datetime.fromtimestamp(int(found[1]), ZONE):%H:%M:%S}"
    return None


def shape(text):
    """How such a line looks with every letter an x and every figure a 9, so that it can be mended without a word of it."""
    return re.sub(r"\d", "9", re.sub(r"[^\W\d_]", "x", text.strip()))[:300]


def lines(paths):
    for path in paths:
        with (gzip.open if path.endswith("gz") else open)(path, "rt", errors="replace") as stream:
            for text in stream:
                if (found := LINE.search(text)) and (clock := clock_of(text[:found.start()]) or clock_of(text)):
                    line, asked, last, unanswered, since, newest, words, named, behind = found.groups()
                    yield dict(clock=clock, line=line, asked=int(asked), last=None if last == "never" else float(last.split()[0]), unanswered=bool(unanswered), since=int(since),
                               newest=float(newest), words=int(words), named=int(named), behind=float(behind))
                elif "called among others: asked" in text:
                    raise SystemExit(f"a line of its kind that this script can't read, {'no time in it' if LINE.search(text) else 'written otherwise'}; its shape: {shape(text)}")


def all_theirs(run):
    """The lines whose last question about whose words was answered "theirs, up to the last word"; none where no such answer is in the record."""
    topics = ("hearing/line", "call/pause")
    rows = rows_of([run], topics)
    file = next((os.path.join(run, n) for n in ("cases.jsonl", "cases.jsonl.gz") if os.path.isdir(run) and os.path.exists(os.path.join(run, n))), None)
    if not rows and file:
        rows = [e for case in cases(file) for e in case.get("events", []) if e.get("t") in topics and isinstance(e.get("b"), dict)]
    if not any(e["t"] == "call/pause" for e in rows):
        raise SystemExit("no call/pause in there: which answer came isn't known. Without --bus the two stand as one")
    asked, theirs, over = {}, set(), set()
    for e in sorted(rows, key=lambda e: e["at"]):
        b = e["b"]
        if e["t"] == "hearing/line" and b.get("final"):
            over.add(b.get("line"))
        elif e["t"] == "hearing/line" and b.get("since_name") and b.get("words"):
            asked[b["line"]] = (b.get("until_us"), len(b["words"].split()))
            theirs.discard(b["line"])
        elif e["t"] == "call/pause" and b.get("theirs") and b.get("line") not in over and asked.get(b.get("line"), (None, 0))[0] == b.get("until_us") and b["theirs"][1] >= asked[b["line"]][1]:
            theirs.add(b["line"])
    return theirs


def kind(one, open_s, theirs):
    if one["last"] is None:
        return "never" if one["newest"] >= open_s else "soon"
    if one["last"] < open_s:
        return "-"
    if one["unanswered"]:
        return "b or d" if theirs is None else "d" if one["line"] in theirs else "b"
    return "c" if one["since"] else "a"


def main(arguments):
    without, arguments = "--without-the-other-lamp" in arguments, [a for a in arguments if a != "--without-the-other-lamp"]
    paths, take, given = [], None, {"--bus": None, "--open": "3", "--from": "00:00:00", "--to": "24:00:00"}
    for a in arguments:
        if take:
            given[take], take = a, None
        elif a in given:
            take = a
        else:
            paths.append(a)
    # The same line can stand in two journals.
    found = {(one["line"], one["clock"]): one for one in lines(paths) if given["--from"] <= one["clock"] < given["--to"]}.values()
    if without:
        if not given["--bus"]:
            raise SystemExit("the other lamp's lines are told by their words: --bus")
        its = its_lines(rows_of([given["--bus"]], ("hearing/line",)))
        print(f"left out, {sum(one['line'] in its for one in found)} calls that were the other lamp's by their words")
        found = [one for one in found if one["line"] not in its]
    if not found:
        raise SystemExit("no call among others stood open to its end, or the build doesn't write it (from 3a7049e278 on): it proves nothing")
    theirs = all_theirs(given["--bus"]) if given["--bus"] else None
    kinds = [(kind(one, float(given["--open"]), theirs), one) for one in sorted(found, key=lambda one: one["clock"])]
    count = collections.Counter(k for k, _ in kinds)
    print(f"{len(kinds)} calls among others stood open to their end\n\n| | what | lines |\n|---|---|---:|")
    for k, what in KINDS.items():
        if k in (("b", "d") if theirs is None else ("b or d",)):
            continue
        print(f"| {k} | {what} | {count[k]} |")
    print("\n| line | its end | | asked | last asked before the end, s | results since | the newest before the end, s | words from the name on | behind the sound, s |\n|---|---|---|---:|---:|---:|---:|---:|---:|")
    for k, one in kinds:
        print(f"| …{one['line'][-9:]} | {one['clock']} | {k} | {one['asked']} | {'-' if one['last'] is None else one['last']} | {one['since']} | {one['newest']} | {one['named']} of {one['words']} | {one['behind']} |")


if __name__ == "__main__":
    main(sys.argv[1:]) if len(sys.argv) > 1 else sys.exit(__doc__)
