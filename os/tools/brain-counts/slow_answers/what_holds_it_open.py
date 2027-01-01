#!/usr/bin/env python3
"""Somebody speaks up over the lamp's voice, has said it all, and their line is over only 3.4 to 5.7 s later (Pipeline on #13392, 8272281701, 1). What holds it open? By the record alone: no model, no sound, never a word.

    python3 -B -I what_holds_it_open.py [--case ID]... RUN...      folders with cases.jsonl(.gz) and bus.jsonl(.gz); --case: its steps one by one, seconds from their last word
    python3 -B -I what_holds_it_open.py --test

Of the last sentence of each case: the line it was said in, and by what stands between their last word and the line's end
  no pause          `pai-hear` told none till shortly before the end, 0.6 s: it went on hearing speech
  paused, resumed   a pause was told, and then it heard somebody again, whom no list has
  waited for a yes  it stood at its last pause for over 1 s, asked, with no answer or a "no"
  a yes, late       the answer itself took over 1 s
  in time           over within 1 s
and beside each whether the lamp's loudspeaker sounded in between, as what's left of its voice may be what was heard.
Bar, set on 1 January before any run: whichever makes half of the late ones is where the piece goes; under 6 late ones it's only told."""
import collections, contextlib, gzip, json, os, statistics, sys, tempfile

ROWS = ("no pause", "paused, resumed", "waited for a yes", "a yes, late")


@contextlib.contextmanager
def opened(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        yield file


def cases_of(run):
    """Of each case's last sentence: its id, and the steps of its line as (ms from their last word, what)."""
    said, steps, starts, played, offs = [], collections.defaultdict(list), {}, [], []
    with opened(run, "cases.jsonl") as file:
        for text in file:
            case = json.loads(text)
            its = [one for one in case.get("said") or [] if one.get("from") and one.get("to")]
            if its:
                said.append((str(case["id"]), its[-1]["from"], its[-1]["to"]))
    with opened(run, "bus.jsonl") as file:
        for text in file:
            if not any(topic in text[:60] for topic in ('"hearing/line"', '"hearing/turn"', '"call/pause"', '"call/verdict"', '"speaker/played"')):
                continue
            row = json.loads(text)
            topic, at, body = row["t"], row["at"], row["b"]
            if topic.startswith("call/") and body.get("at_us"):
                offs.append(at - body["at_us"] / 1_000)
            if topic == "speaker/played":
                if (body.get("level") or 0) > 0.02 and body["end_us"] > body["start_us"]:
                    played.append((body["start_us"] / 1_000, body["end_us"] / 1_000))
                continue
            line = body.get("line")
            if not line:
                continue
            if topic == "hearing/turn":
                steps[line].append((at, body["state"]))
                starts.setdefault(line, at)
                if body["state"] == "speaking" and body.get("since_us"):
                    starts[line] = min(starts[line], at)
            elif topic == "hearing/line":
                steps[line].append((at, "words, final" if body.get("final") else "words at a pause" if body.get("until_us") else "words"))
            elif topic == "call/pause":
                steps[line].append((at, {"asked": "asked", "yes": "done", "no": "goes on"}.get(body.get("finished"), "can't say")))
            elif body.get("settled"):
                steps[line].append((at, "verdict"))
    off = statistics.median(offs) if offs else 0
    for case, since, until in said:
        # The newest line that had begun before they were through, and wasn't over before they began.
        over = lambda line: next((at for at, what in steps[line] if what == "ended"), float("inf"))
        mine = max((line for line, at in starts.items() if at < until + 300 and over(line) > since), key=lambda line: starts[line], default=None)
        if mine is None:
            yield case, None, False
            continue
        its = sorted(steps[mine])
        # One state told again and again is one step.
        its = [one for n, one in enumerate(its) if not n or one[1] != its[n - 1][1]]
        end = over(mine)
        yield case, [(round(at - until), what) for at, what in its], any(a + off < end and b + off > until for a, b in played)


def row_of(its):
    end = next((at for at, what in its if what == "ended"), None)
    if end is None:
        return None
    if end <= 1_000:
        return "in time"
    behind = [(at, what) for at, what in its if -500 <= at <= end]
    pauses = [at for at, what in behind if what == "pausing"]
    if not pauses or pauses[0] > end - 600:
        return ROWS[0]
    last = pauses[-1]
    if len(pauses) > 1:
        return ROWS[1]
    yes = next((at for at, what in behind if what == "done" and at >= last), None)
    return ROWS[3] if yes is not None else ROWS[2]


def report(rows, out=print):
    count, lamp, ends = collections.Counter(), collections.Counter(), collections.defaultdict(list)
    for _, its, sounded in rows:
        row = "no line" if its is None else row_of(its) or "not over"
        count[row] += 1
        lamp[row] += sounded
        if its:
            ends[row] += [at for at, what in its if what == "ended"][:1]
    out("| | cases | the lamp sounded in between | the line was over, s behind their last word, middle |\n|---|---:|---:|---:|")
    for row in ("in time", *ROWS, "not over", "no line"):
        out(f"| {row} | {count[row]} | {lamp[row]} | " + (f"{statistics.median(ends[row]) / 1_000:.1f}" if ends[row] else "-") + " |")
    late = sum(count[row] for row in ROWS)
    where = [row for row in ROWS if late and 2 * count[row] >= late]
    out("\n**" + (f"{late} late ones, too few for a verdict" if late < 6 else "the piece: " + " · ".join(where) if where else "no piece") + "**")


def test():
    start = 1_798_430_000_000
    with tempfile.TemporaryDirectory() as run:
        cases, rows = [], []
        for n, steps in enumerate((((300, "pausing"), (900, "ended")), ((3_800, "pausing"), (4_200, "ended")), ((300, "pausing"), (900, "speaking"), (3_000, "pausing"), (3_900, "ended")), ((300, "pausing"), (2_900, "ended")))):
            at = start + n * 60_000
            cases.append({"id": f"c{n}", "said": [{"from": at - 9_000, "to": at - 8_000}, {"from": at, "to": at + 2_000}]})
            row = lambda ms, state: rows.append({"t": "hearing/turn", "at": at + ms, "b": {"line": str(n), "state": state, "since_us": 1}})
            row(300, "speaking"), row(1_500, "speaking")
            for ms, state in steps:
                row(2_000 + ms, state)
        rows.append({"t": "call/pause", "at": start + 180_000 + 4_700, "b": {"line": "3", "finished": "yes", "at_us": 184_700_000}})
        rows.append({"t": "speaker/played", "at": start, "b": {"level": .3, "start_us": 63_000_000, "end_us": 65_000_000}})
        for name, some in (("cases.jsonl", cases), ("bus.jsonl", rows)):
            open(os.path.join(run, name), "w").write("\n".join(map(json.dumps, some)) + "\n")
        got = list(cases_of(run))
    assert [row_of(its) for _, its, _ in got] == ["in time", "no pause", "paused, resumed", "a yes, late"], got
    assert [sounded for _, _, sounded in got] == [False, True, False, False], got
    told = []
    report(got * 3, told.append)
    assert told[-1] == "\n**no piece**" and "| no pause | 3 | 3 | 4.2 |" in told, told
    print("all as it should be")


if __name__ == "__main__":
    args, only = sys.argv[1:], []
    while args and args[0] == "--case":
        only.append(args[1])
        args = args[2:]
    if args == ["--test"]:
        test()
    elif args:
        rows = [one for run in args for one in cases_of(run)]
        for case, its, sounded in rows:
            if case in only and its:
                print(f"{case}: " + " · ".join(f"{at / 1_000:.1f} {what}" for at, what in its))
        report(rows)
    else:
        sys.exit(__doc__)
