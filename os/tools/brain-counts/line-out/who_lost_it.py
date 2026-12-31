#!/usr/bin/env python3
"""For 43 seconds on 31 December the ear had no connection to speech to text, neither to the relay's nearer server nor to the relay itself (Pipeline, #13270, 8241139382). Whose fault is such a gap: the lamp's line out, or the service?

    python3 -B -I who_lost_it.py JOURNAL...      the lamp's journal, plain, gzip or xz, with a date or `short-unix`; no model, no address and no word printed
    python3 -B -I who_lost_it.py --test

The ear, the voice and the talk (`pai-hear`, `pai-speak`, `pai-mind`) each say "the relay's nearer server failed" by one and the same piece of code (`pai_ipc::near`), and the ear "no connection", in time or for a whole line. A gap is the ear's failures less than 30 s apart. The talk and the thinking have sentences of their own for no answer ("the model failed", "no answer in time", "transport"): from 5 s before a gap to 5 s behind it they count as failing with it (Pipeline, 8241550704: the first version didn't know them and saw the ear alone). A slow model alone makes no gap. The journals may lie apart by program: they are merged by their time here.
  two programs and more in it    they ask different services over the same line: the line out of the lamp, or the relay's door
  the ear alone                  the speech service, or nobody else asked just then: how many lines the others wrote in the gap stands beside it
Bar, set before any run: of the gaps of 10 s and more, half and more with two programs: whoever has the lamp's network and `pai-cloud` has to look. A quarter and fewer: it's the speech service. Between, or under 4 such gaps: no verdict."""
import collections, datetime, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "told_as_finished"))
import changed

FAILED = re.compile(r"nearer server failed|no connection\b")
NO_ANSWER = re.compile(r"nearer server failed|no connection\b|model failed|no answer in time|\btransport\b")
BESIDE = 5
PROGRAM = re.compile(r"\b(pai-[a-z-]+)\[\d+\]:")
CLOCK = re.compile(r"(?<!\d)(\d\d):(\d\d):(\d\d)(?:\.\d+)?\b")
DAY = re.compile(r"(\d{4}-\d\d-\d\d|[A-Z][a-z]{2} +\d{1,2})")
ASK = ("pai-hear", "pai-mind", "pai-speak", "pai-thought", "pai-seen", "pai-cloud")


def rows(lines):
    """(seconds, day and time as told, program, failed). Without a year or a zone: only what lies between two lines counts."""
    days, last = 0, None
    for text in lines:
        program = PROGRAM.search(text[:200])
        if not program:
            continue
        unix = re.match(r"\s*(\d{10}\.\d+)", text)
        if unix:
            at = float(unix[1])
            told = datetime.datetime.fromtimestamp(at, datetime.timezone(datetime.timedelta(hours=7))).strftime("%d %b %H:%M")
        else:
            clock = CLOCK.search(text[: program.start()])
            if not clock:
                continue
            seconds = int(clock[1]) * 3600 + int(clock[2]) * 60 + int(clock[3])
            days += last is not None and seconds < last - 43_200
            last, at = seconds, days * 86_400 + seconds
            day = DAY.search(text[: program.start()])
            if day:
                # Told without its year, January comes behind December.
                year, form = ("", "%Y-%m-%d") if day[1][0].isdigit() else ("2001 " if day[1][:3] in ("Jan", "Feb", "Mar") else "2000 ", "%Y %b %d")
                at = datetime.datetime.strptime(year + " ".join(day[1].split()), form).toordinal() * 86_400 + seconds
            told = f"{day[1] if day else ''} {clock[1]}:{clock[2]}".strip()
        yield at, told, program[1], bool((FAILED if program[1] == "pai-hear" else NO_ANSWER).search(text))


def gaps(told):
    out, beside = [], []
    for at, when, program, failed in told:
        beside.append((at, program, failed))
        if not failed or program != "pai-hear":
            continue
        if out and at - out[-1]["to"] <= 30:
            out[-1]["to"] = at
        else:
            out.append({"from": at, "to": at, "when": when, "who": collections.Counter()})
        out[-1]["who"][program] += 1
    for gap in out:
        near = [(program, failed) for at, program, failed in beside if gap["from"] - BESIDE <= at <= gap["to"] + BESIDE and program in ASK and program != "pai-hear"]
        gap["who"].update(program for program, failed in near if failed)
        gap["others"] = collections.Counter(program for program, _ in near if program not in gap["who"])
    return out


def report(some, out=print):
    long = [gap for gap in some if gap["to"] - gap["from"] >= 10]
    out(f"{len(some)} gaps, {len(long)} of 10 s and more\n\n| from | seconds | who failed, how often | who else wrote meanwhile, lines |\n|---|---:|---|---|")
    tell = lambda counted: " · ".join(f"{name} {many}" for name, many in counted.most_common()) or "nobody"
    for gap in long:
        out(f"| {gap['when']} | {gap['to'] - gap['from']:.0f} | {tell(gap['who'])} | {tell(gap['others'])} |")
    several = sum(len(gap["who"]) > 1 for gap in long)
    out("\n**" + ("under 4 gaps: no verdict" if len(long) < 4 else "the line out, or the relay's door" if 2 * several >= len(long) else "the speech service" if 4 * several <= len(long) else "between the bars: no verdict") + f": two programs and more in {several} of {len(long)}**")


def journals(given):
    """All of them, merged by their time. In a folder what holds no program's line is passed over and named; a file given by its name ends the count."""
    every = []
    for one in given:
        folder = os.path.isdir(one)
        for name in sorted(os.path.join(one, inside) for inside in os.listdir(one)) if folder else [one]:
            if os.path.isdir(name):
                continue
            with changed.opened(name) as file:
                told = list(rows(file))
            if not told and not folder:
                sys.exit(f"{os.path.basename(name)}: no line of a pai- program with a time in it: NOT COUNTED")
            if not told:
                print(f"{os.path.basename(name)}: no program's line in it, passed over", file=sys.stderr)
            every += told
    if not every:
        sys.exit("no program's line in any of them: NOT COUNTED")
    return sorted(every, key=lambda row: row[0])


def test():
    line = lambda clock, program, what: f"{'Dec 31' if clock[0] != '0' else 'Jan  1'} {clock} lamp {program}[12]: {program}: {what}\n"
    near, none = "the relay's nearer server failed (x): its own address is asked", "speech to text: no connection in time"
    journal = [line("23:59:50", "pai-hear", near), line("23:59:55", "pai-mind", "said a secret"), line("00:00:05", "pai-hear", none), line("00:05:00", "pai-hear", near), line("00:05:06", "pai-hear", none), line("00:05:12", "pai-mind", near), line("00:05:10", "pai-thought", "the model failed: no answer in time: transport"), line("00:12:00", "pai-mind", "the model failed: no answer in time"), line("00:20:00", "pai-hear", near), "no program at all\n"]
    some, said = gaps(rows(journal)), []
    assert [(gap["to"] - gap["from"], dict(gap["who"])) for gap in some] == [(15, {"pai-hear": 2}), (6, {"pai-hear": 2, "pai-thought": 1}), (0, {"pai-hear": 1})], some
    report(some, said.append)
    assert "3 gaps, 1 of 10 s" in said[0] and "| Dec 31 23:59 | 15 | pai-hear 2 | pai-mind 1 |" in said and "no verdict: two programs and more in 0 of 1" in said[-1] and "secret" not in "".join(said), said
    report([{**some[1], "to": some[1]["from"] + 12}] * 4, said.append)
    assert "the line out" in said[-1]
    apart = sorted([*rows([line("08:49:28", "pai-hear", near), line("08:50:11", "pai-hear", "a whole line: no connection")]), *rows([line("08:49:59", "pai-mind", "the model failed: no answer in time")])], key=lambda row: row[0])
    # Two failures 43 s apart are two gaps, and the talk's lies in neither; with one more between them it's one.
    assert len(gaps(apart)) == 2
    joined = gaps(sorted([*apart, *rows([line("08:49:50", "pai-hear", none)])], key=lambda row: row[0]))
    assert len(joined) == 1 and joined[0]["who"]["pai-mind"] == 1, joined
    assert next(rows(["2026-12-31T23:59:59 lamp pai-hear[1]: x"]))[0] + 1 == next(rows(["2027-01-01T00:00:00 lamp pai-hear[1]: x"]))[0]
    unix = gaps(rows(["1798681768.5 lamp pai-hear[1]: " + near, "1798681790.5 lamp pai-hear[1]: " + none]))
    assert unix[0]["to"] - unix[0]["from"] == 22
    report(unix * 4, said.append)
    assert "the speech service: two programs and more in 0 of 4" in said[-1]
    print("all as it should be")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if not sys.argv[1:]:
        sys.exit(__doc__)
    report(gaps(journals(sys.argv[1:])))


if __name__ == "__main__":
    main()
