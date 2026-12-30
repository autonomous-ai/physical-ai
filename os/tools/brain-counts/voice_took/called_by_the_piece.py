#!/usr/bin/env python3
"""Which calls has the piece with the lamp's name made all by itself? That's what ten's two mends (`ab3b2d99e7`, `5efeccb9fe`, #13270 8237129327) can add, wrongly or rightly, and nothing else is.

    python3 -B -I called_by_the_piece.py [--from HH:MM] [--to HH:MM] [--played CASES.jsonl[.gz] ...] [--ids] -- RUN...      no model, no word printed
    python3 -B -I called_by_the_piece.py --test

By contract 0.547 a line with `sound.named` and no "lamp" in its own words is a call, and no model is asked. So these are told apart line by line, on the very day itself: no other day is needed beside it, and none would do. People's talk
brings some five wrong calls an hour by the judge alone, up and down from hour to hour, so "one more than yesterday" can't be seen in a sum.
  by the piece alone    settled as the lamp's, `named`, and "lamp" not among its words
  taken back            the same, but settled as somebody else's in the end, or a later settled verdict says so
  named, name written   its own words have it: the piece changed nothing
Topics: hearing/line, call/verdict. --played: lists that sounded in that time; their lines stand by themselves, as they're no people. --ids: the lines' ids, for whoever may read them on that Mac and says of each: meant for it, or not.
It gives no verdict: which of them was wrong a reader says. ten's word for going out again is "more than one": here that's more than one *of these* that wasn't meant for the lamp, in a day of people's talk or in an evening of television."""
import argparse, collections, datetime, gzip, importlib.util, json, os, re

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("voice", os.path.join(HERE, "../voice_among_people/voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
ALONE, BACK, WRITTEN = "by the piece alone", "taken back", "named, name written"


def clips_of(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt") as rows:
        return [(part["from"], part["to"]) for case in map(json.loads, filter(str.strip, rows)) for part in case.get("said") or [] if part.get("from") and part.get("to")]


def lines_of(rows, clips=()):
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
    out = []
    for name, line in lines.items():
        if not line["named"] or not line["settled"]:
            continue
        written = "lamp" in re.findall(r"[^\W_]+", (line["words"] or "").lower())
        kind = WRITTEN if written else ALONE if line["settled"][-1] else BACK
        out.append({"line": name, "kind": kind, "ours": any(line["from"] < to and line["to"] > since for since, to in clips)})
    return out


def tell(lines, hours, ids=False, out=print):
    out(f"| {hours:.1f} hours | nobody's clip | with a clip of ours |\n|---|---:|---:|")
    for kind in (ALONE, BACK, WRITTEN):
        out(f"| {kind} | {sum(one['kind'] == kind and not one['ours'] for one in lines)} | {sum(one['kind'] == kind and one['ours'] for one in lines)} |")
    if ids:
        for one in lines:
            if one["kind"] == ALONE and not one["ours"]:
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
    print("ok")


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00"), asks.add_argument("--to", dest="ends", default="24:00"), asks.add_argument("--played", nargs="*", default=[])
    asks.add_argument("--ids", action="store_true"), asks.add_argument("--test", action="store_true"), asks.add_argument("runs", nargs="*")
    args = asks.parse_args()
    if args.test:
        return test()
    if not args.runs:
        asks.error("which records? (behind --)")
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    clips, every, hours = [clip for path in args.played for clip in clips_of(path)], [], 0
    for run in args.runs:
        rows = [row for row in V.rows(run) if args.begins <= clock(row[0]) < args.ends and row[1] in ("hearing/line", "call/verdict")]
        if not {"hearing/line", "call/verdict"} <= {row[1] for row in rows}:
            print(f"{os.path.basename(run.rstrip('/'))}: left out, not both topics are in it")
            continue
        hours += (max(row[0] for row in rows) - min(row[0] for row in rows)) / 3_600_000
        every += lines_of(rows, clips)
    tell(every, hours, args.ids)


if __name__ == "__main__":
    main()
