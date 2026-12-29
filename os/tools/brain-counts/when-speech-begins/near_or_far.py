#!/usr/bin/env python3
"""Were a list's lines read at the relay's nearer server, or at the far address? (#13080: one evening was 0.2 s quicker than three others, and the build wasn't it.)

    near_or_far.py --journal JOURNAL [--journal JOURNAL ...] LIST...      pai-hear's journal, plain or .gz, and folders of played lists (cases.jsonl[.gz])

pai-hear leaves the nearer server alone once it failed, until pai-cloud has asked the relay again, ten minutes or so. A lamp that slept took its own "only the room's
own reader hears" for such a failure (hear-m2, 8168005827). A program begun anew knows of no failure. For each list: the last failure before it and in it, why, by
kind alone, and when pai-hear began last. No words."""
import datetime, gzip, json, os, re, sys

WHEN = re.compile(r"^(?:(\d{10})\.\d+ |(\d{4})-(\d\d)-(\d\d)[T ](\d\d:\d\d:\d\d)|(\w{3}) +(\d+) (\d\d:\d\d:\d\d))")
KINDS = (("asleep", "it slept"), ("no last words", "no last words in time"), ("no whole line", "no whole line in time"), ("connect", "no connection"))
STARTS = ("Started pai-hear", "Started Pai Hear", "whether somebody speaks is told by", "pai-hear: ready")


def lines(files, year):
    for file in files:
        with (gzip.open if file.endswith(".gz") else open)(file, "rt", errors="replace") as journal:
            for line in journal:
                if not (when := WHEN.match(line)):
                    continue
                if when[1]:
                    at = datetime.datetime.fromtimestamp(int(when[1]))
                elif when[2]:
                    at = datetime.datetime.fromisoformat(f"{when[2]}-{when[3]}-{when[4]}T{when[5]}")
                else:
                    at = datetime.datetime.strptime(f"{year} {when[6]} {when[7]} {when[8]}", "%Y %b %d %H:%M:%S")
                yield at, line


def main(given):
    journals = []
    while given[:1] == ["--journal"]:
        journals.append(given[1])
        given = given[2:]
    lists = []
    for folder in given:
        name = next(one for one in ("cases.jsonl", "cases.jsonl.gz") if os.path.exists(os.path.join(folder, one)))
        with (gzip.open if name.endswith("gz") else open)(os.path.join(folder, name), "rt") as cases:
            said = [one for line in cases if line.strip() for one in json.loads(line).get("said") or [] if one.get("from") and one.get("to")]
        at = lambda ms: datetime.datetime.fromtimestamp(ms / 1000)
        lists.append((os.path.basename(folder.rstrip("/")), at(min(one["from"] for one in said)), at(max(one["to"] for one in said))))
    failed, begun, last, seen = [], [], {}, 0
    for at, line in lines(journals, lists[0][1].year):
        seen += 1
        if "nearer server failed" in line:
            failed.append((at, next((kind for word, kind in KINDS if word in line), "something else")))
        elif any(word in line for word in STARTS):
            begun.append(at)
        # A process number that wasn't there before: begun anew, whatever its first line says.
        if (pid := re.search(r"pai-hear\[(\d+)\]", line)) and pid[1] != last.get("pid"):
            last["pid"] = pid[1]
            begun.append(at)
    if not seen:
        raise SystemExit("no line of these journals has a time it can read: it proves nothing")
    print(f"{seen} lines read; {len(failed)} times the nearer server was left in these journals\n\n| list | from, to | pai-hear began | the last failure before it | why | failures in it |\n|---|---|---|---|---|---|")
    for name, first, end in sorted(lists, key=lambda one: one[1]):
        start = max((at for at in begun if at <= first), default=None)
        before = max(((at, why) for at, why in failed if at <= first and (start is None or at >= start)), default=None)
        inside = [(at, why) for at, why in failed if first < at <= end]
        ago = lambda at: f"{(first - at).total_seconds() / 60:.0f} min before"
        print(f"| {name} | {first:%H:%M} to {end:%H:%M} | {ago(start) if start else 'before the journal'} | {ago(before[0]) if before else '**none since it began**'} | {before[1] if before else '-'} | "
              + (", ".join(f"{at:%H:%M} {why}" for at, why in inside) or "none") + " |")


if __name__ == "__main__":
    if sys.argv[1:2] != ["--journal"] or len(sys.argv) < 4:
        sys.exit(__doc__)
    main(sys.argv[1:])
