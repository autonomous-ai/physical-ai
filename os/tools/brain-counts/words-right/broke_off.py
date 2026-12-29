#!/usr/bin/env python3
"""A call among others: was anybody still asked whose the words are, or had the reading for it broken off?

  broke_off.py RUN JOURNAL [JOURNAL ...]     RUN: a folder with bus.jsonl[.gz], or such a file; JOURNAL: pai-hear's, seconds since 1970 or short-iso in front, .gz too

Of every line in which that was asked: how long before its end the last question was, how many words the room's reader wrote after it, and whether the journal says that
what followed the name isn't heard any more, and when. Times and counts, no words. Python 3.12."""
import datetime, gzip, json, os, re, statistics, sys

BROKE = re.compile(r"^(\S+) .*line (\S+): what followed the lamp's name isn't heard")


def opened(path):
    return gzip.open(path, "rt", errors="replace") if path.endswith(".gz") else open(path, errors="replace")


def at_ms(stamp):
    try:
        return float(stamp) * 1000
    except ValueError:
        return datetime.datetime.fromisoformat(stamp).timestamp() * 1000


def rows(run):
    path = run if os.path.isfile(run) else next(os.path.join(run, name) for name in ("bus.jsonl", "bus.jsonl.gz") if os.path.exists(os.path.join(run, name)))
    with opened(path) as stream:
        for text in stream:
            if '"hearing/line"' not in text:
                continue
            row = json.loads(text)
            head, body = row.get("header") or {}, row.get("b", row.get("payload"))
            if head.get("topic", row.get("t")) == "hearing/line" and isinstance(body, dict):
                yield head.get("at_unix_ms", row.get("at", row.get("at_unix_ms"))), body


def main(run, journals):
    broke, stamps = {}, 0
    for path in journals:
        with opened(path) as stream:
            for text in stream:
                try:
                    at_ms(text.split(" ", 1)[0])
                    stamps += 1
                except ValueError:
                    continue
                if found := BROKE.search(text):
                    broke.setdefault(found[2], []).append(at_ms(found[1]))
    if not stamps:
        sys.exit("no line of the journal has a time that can be read: it proves nothing")
    lines = {}
    for at, body in rows(run):
        one = lines.setdefault(body.get("line"), {"asked": [], "words": [], "over": None})
        count = len((body.get("words") or "").split())
        if body.get("since_name"):
            one["asked"].append(at)
        elif body.get("final") and one["over"] is None:
            one["over"] = at
        elif body.get("again") is None and count:
            one["words"].append((at, count))
    of = {name: one for name, one in lines.items() if one["asked"] and one["over"]}
    print(f"{len(lines)} lines; in {len(of)} it was asked whose the words are; {sum(len(at) for at in broke.values())} readings broke off, in {len(broke)} lines, {sum(name in of for name in broke)} of them here\n")
    print("| line | its end | asked | last asked before the end, s | words written after that | broke off before the end, s |\n|---|---|---:|---:|---:|---|")
    waits = {True: [], False: []}
    for name, one in sorted(of.items(), key=lambda pair: pair[1]["over"]):
        last, over = one["asked"][-1], one["over"]
        had = max((count for at, count in one["words"] if at <= last), default=0)
        more = max(0, max((count for _, count in one["words"]), default=0) - had)
        waits[name in broke].append((over - last) / 1000)
        clock = datetime.datetime.fromtimestamp(over / 1000).strftime("%H:%M:%S")
        print(f"| {name[-12:]} | {clock} | {len(one['asked'])} | {(over - last) / 1000:.1f} | {more} | {', '.join(f'{(over - at) / 1000:.1f}' for at in broke.get(name, [])) or '-'} |")
    for which, name in ((True, "broke off"), (False, "read to the end")):
        if waits[which]:
            print(f"\n{name}: {len(waits[which])} lines, last asked {statistics.median(waits[which]):.1f} s before the end in the middle, {sum(wait >= 3 for wait in waits[which])} of them 3 s and more")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:]) if len(sys.argv) > 2 else sys.exit(__doc__)
