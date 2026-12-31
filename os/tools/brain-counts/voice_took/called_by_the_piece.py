#!/usr/bin/env python3
"""Which calls has the piece with the lamp's name made all by itself? That's what ten's two mends (`ab3b2d99e7`, `5efeccb9fe`, #13270 8237129327) can add, wrongly or rightly, and nothing else is.

    python3 -B -I called_by_the_piece.py [--from HH:MM] [--to HH:MM] [--played CASES.jsonl[.gz] ...] [--ids] [--would JOURNAL] -- RUN...      no model, no word printed
    python3 -B -I called_by_the_piece.py --test

By contract 0.547 a line with `sound.named` and no "lamp" in its own words is a call, and no model is asked. So these are told apart line by line, on the very day itself: no other day is needed beside it, and none would do. People's talk
brings some five wrong calls an hour by the judge alone, up and down from hour to hour, so "one more than yesterday" can't be seen in a sum.
  by the piece alone    settled as the lamp's, `named`, and "lamp" not among its words
  taken back            the same, but settled as somebody else's in the end, or a later settled verdict says so
  named, name written   its own words have it: the piece changed nothing
Topics: hearing/line, call/verdict. --played: lists that sounded in that time; their lines stand by themselves, as they're no people. --ids: the lines' ids, for whoever may read them on that Mac and says of each: meant for it, or not.
--would JOURNAL: for the day in silence, on which nobody is told and so nothing stands on the bus. `pai-hear`'s journal, plain, gzip or xz, with its rows "the name's piece, silent: ID read, with the name, only by …, its line …" (`1b5baef0f7`). Rows without the
name are passed over, and those whose line was "told already": there the piece would have come too late to change it. A table for each mend by itself, and one for both together. Any other file: a line's id in each row, and nothing else of it is read. Of those lines:
  would have called     "lamp" not among its words, and settled as somebody else's: it's these that would be new, right or wrong
  called all the same   settled as the lamp's without it
  name written          its own words have it
  not in the record     an id the bus has no settled line for
It gives no verdict: which of them was wrong a reader says. ten's word for going out again is "more than one": here that's more than one *of these* that wasn't meant for the lamp, in a day of people's talk or in an evening of television."""
import argparse, collections, datetime, importlib.util, json, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "../voice_among_people/voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
ALONE, BACK, WRITTEN = "by the piece alone", "taken back", "named, name written"
NEW, ANYHOW, STANDS, GONE = "would have called", "called all the same", "name written", "not in the record"


def clips_of(path):
    with V.opened(path) as rows:
        return [(part["from"], part["to"]) for case in map(json.loads, filter(str.strip, rows)) for part in case.get("said") or [] if part.get("from") and part.get("to")]


def written(line):
    return "lamp" in re.findall(r"[^\W_]+", (line["words"] or "").lower())


def read(rows):
    lines = {}
    for at, topic, body in sorted((row for row in rows if row[1] in ("hearing/line", "call/verdict") and row[2].get("line")), key=lambda row: row[0]):
        line = lines.setdefault(body["line"], {"from": at, "to": at, "named": False, "words": None, "settled": []})
        line["to"] = at
        if topic == "hearing/line":
            line["named"] |= bool((body.get("sound") or {}).get("named"))
            if body.get("final"):
                line["words"] = body.get("words")
        elif body.get("settled"):
            line["settled"].append(bool(body["called"]["open"]))
    return lines


def lines_of(rows, clips=()):
    out = []
    for name, line in read(rows).items():
        if not line["named"] or not line["settled"]:
            continue
        kind = WRITTEN if written(line) else ALONE if line["settled"][-1] else BACK
        out.append({"line": name, "kind": kind, "ours": any(line["from"] < to and line["to"] > since for since, to in clips)})
    return out


def would(rows, ids, clips=()):
    """Of the lines that the piece called in silence: what would have been new."""
    lines = {name: line for name, line in read(rows).items() if line["settled"]}
    out = []
    for name in sorted(ids):
        line = lines.get(name)
        kind = GONE if not line else STANDS if written(line) else ANYHOW if line["settled"][-1] else NEW
        out.append({"line": name, "kind": kind, "ours": bool(line) and any(line["from"] < to and line["to"] > since for since, to in clips)})
    return out


def ids_of(rows, lines):
    """The ids in a journal's rows: whatever looks like one of the ear's, and any the record knows."""
    found = set()
    for row in rows:
        found |= {word for word in re.findall(r"[\w-]+", row) if re.fullmatch(r"[\w-]+-line-\d+", word) or word in lines and word != "line"}
    return found


ROW = re.compile(r"the name's piece, silent: (\S+) (.*?), only by (.*?), .*\bits line (open|over, its words to come|told already)\b")


def silent(rows):
    """By the mend that alone would have read it: the lines whose piece had the name in time; and what else the journal tells of the trial. None where it isn't that journal."""
    by, passed = {"the Hey's mend": set(), "the reader's mend": set(), "both mends": set()}, collections.Counter()
    for row in rows:
        found = ROW.search(row)
        if not found:
            continue
        name, came, only, stands = found.groups()
        passed["read for the trial"] += 1
        if came != "read, with the name":
            passed["without the name"] += 1
        elif stands == "told already":
            passed["with it, but too late"] += 1
        else:
            by[only].add(name)
    return (by, passed) if passed else None


def tell(lines, hours, ids=False, out=print, kinds=(ALONE, BACK, WRITTEN)):
    out(f"| {hours:.1f} hours | nobody's clip | with a clip of ours |\n|---|---:|---:|")
    for kind in kinds:
        out(f"| {kind} | {sum(one['kind'] == kind and not one['ours'] for one in lines)} | {sum(one['kind'] == kind and one['ours'] for one in lines)} |")
    if ids:
        for one in lines:
            if one["kind"] == kinds[0] and not one["ours"]:
                out(f"  {one['line']}")


def test():
    line = lambda at, name, words, named=True, final=True: (at, "hearing/line", {"line": name, "final": final, "words": words, "sound": {"named": named}})
    settled = lambda at, name, open_, done=True: (at, "call/verdict", {"line": name, "settled": done, "called": {"open": open_}})
    rows = [line(10, "a", "hey ma'am what time is it"), settled(20, "a", True), line(30, "b", "Hey Lamp, hello"), settled(40, "b", True), line(50, "c", "hey lamb"), settled(60, "c", True), settled(70, "c", False),
            line(80, "d", "no name", named=False), settled(90, "d", True), line(100, "e", "never settled"), settled(110, "e", True, done=False), line(200, "f", None), settled(210, "f", True),
            # Said again without its sound, as by a second reading: what was known stays known.
            line(300, "g", "one", final=False), (310, "hearing/line", {"line": "g", "final": True, "words": "one two"}), settled(320, "g", True)]
    got = lines_of(rows, [(195, 205)])
    assert [(one["line"], one["kind"], one["ours"]) for one in got] == [("a", ALONE, False), ("b", WRITTEN, False), ("c", BACK, False), ("f", ALONE, True), ("g", ALONE, False)], got
    said = []
    tell(got, 1.0, True, said.append)
    assert f"| {ALONE} | 2 | 1 |" in said and said[-2:] == ["  a", "  g"] and "ma'am" not in "\n".join(said), said
    # In silence nothing is `named`; the ids come from the journal, whatever else stands in its rows.
    rows += [line(400, "run-line-7", "hey ma'am", named=False), settled(410, "run-line-7", False)]
    got = would(rows, ids_of(["31 Dec pai-hear: line run-line-7: the piece said the name", "line b", "nothing here"], read(rows)) | {"d", "x-line-9"}, [])
    assert [(one["line"], one["kind"]) for one in got] == [("b", STANDS), ("d", ANYHOW), ("run-line-7", NEW), ("x-line-9", GONE)], got
    said = []
    tell(got, 1.0, True, said.append, (NEW, ANYHOW, STANDS, GONE))
    assert f"| {NEW} | 1 | 0 |" in said and said[-1] == "  run-line-7", said
    row = lambda name, came="read, with the name", only="the Hey's mend", stands="open": f"Jan 02 09:00:00 lamp pai-hear[7]: pai-hear: the name's piece, silent: {name} {came}, only by {only}, no talk, 1200 ms of speech before it, not over its voice, its line {stands}, 1.5 s read in 400 ms"
    by, passed = silent([row("run-line-7"), row("run-line-8", "read, without the name"), row("run-line-9", "read, the lamp but no call"), row("run-line-5", stands="told already"), row("run-line-6", only="both mends", stands="over, its words to come"),
                         row("run-line-4", only="the reader's mend"), "pai-hear: the name's piece: read, with the name, its line open, 1.5 s read in 400 ms"])
    assert by == {"the Hey's mend": {"run-line-7"}, "the reader's mend": {"run-line-4"}, "both mends": {"run-line-6"}} and passed == {"read for the trial": 6, "without the name": 2, "with it, but too late": 1}, (by, passed)
    assert silent(["run-line-7 said the name"]) is None
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00"), asks.add_argument("--to", dest="ends", default="24:00"), asks.add_argument("--played", nargs="*", default=[])
    asks.add_argument("--ids", action="store_true"), asks.add_argument("--would"), asks.add_argument("--test", action="store_true"), asks.add_argument("runs", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.runs:
        asks.error("which records? (behind --)")
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    clips, every, hours, all_ = [clip for path in args.played for clip in clips_of(path)], [], 0, []
    for run in args.runs:
        rows = [row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends and row[1] in ("hearing/line", "call/verdict")]
        if not {"hearing/line", "call/verdict"} <= {row[1] for row in rows}:
            print(f"{os.path.basename(run.rstrip('/'))}: left out, not both topics are in it")
            continue
        hours += (max(row[0] for row in rows) - min(row[0] for row in rows)) / 3_600_000
        every += lines_of(rows, clips)
        all_ += rows
    if args.would:
        with V.opened(args.would) as file:
            journal = file.readlines()
        kinds, trial = (NEW, ANYHOW, STANDS, GONE), silent(journal)
        if trial is None:
            return tell(would(all_, ids_of(journal, read(all_)), clips), hours, args.ids, kinds=kinds)
        by, passed = trial
        print(" · ".join(f"{name} {many}" for name, many in passed.items()))
        hey, reader = by["the Hey's mend"], by["the reader's mend"]
        for name, ids in (("the Hey's mend alone", hey), ("the reader's mend alone", reader), ("both", hey | reader | by["both mends"])):
            print(f"\n**{name}**\n")
            tell(would(all_, ids, clips), hours, args.ids, kinds=kinds)
        return
    tell(every, hours, args.ids)


if __name__ == "__main__":
    main()
