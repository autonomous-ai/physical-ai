#!/usr/bin/env python3
"""How much of the talk's question did its model know from before? From the lamp's own log, for the head with the state last (`cut_where_it_moves`).

    python3 -B known.py --journal FILE_OR_FOLDER [--from HH:MM --to HH:MM]

FILE is a log as `journalctl -o json` or `-o short-unix` writes it, .gz or not; of a folder, each `*-mind.json.gz` in it. It reads the lines `an ask: the talk` alone: sizes and clocks, no word of anybody.
**Bar, set on 28 Dec before it ran on a lamp:** at least 60 of a hundred tokens; until then it was 19 of a hundred (28 Dec, 10:07 to 18:17, 636 finished talks). Below that it goes out
again. The time to the first word is printed beside it, then 670 ms in the middle: no bar, and none was promised.
A talk given up before its end tells nothing: the service counts only at the end. Fewer than 20 finished: no verdict."""
import argparse
import datetime
import gzip
import json
import pathlib
import re
import statistics

ASK = re.compile(r"an ask: the talk, told .*?; (\d+) tokens, (?:(\d+) known from before, )?.*?begun at (\d+) ms")


def main():
    want = argparse.ArgumentParser()
    want.add_argument("--journal", required=True, type=pathlib.Path)
    want.add_argument("--from", dest="since", default="00:00")
    want.add_argument("--to", default="24:00")
    args = want.parse_args()
    files = sorted(args.journal.rglob("*-mind.json.gz")) if args.journal.is_dir() else [args.journal]
    seen = set()
    for path in files:
        with (gzip.open if path.suffix == ".gz" else open)(path, "rt", errors="replace") as log:
            for line in log:
                if "an ask: the talk" not in line:
                    continue
                try:
                    row = json.loads(line) if line.startswith("{") else {"MESSAGE": line, "__REALTIME_TIMESTAMP": float(line.split()[0]) * 1e6}
                except ValueError:
                    continue
                found = ASK.search(row["MESSAGE"]) if isinstance(row.get("MESSAGE"), str) else None
                if found and (at := int(row.get("__REALTIME_TIMESTAMP") or 0)):
                    clock = datetime.datetime.fromtimestamp(at / 1e6, datetime.timezone(datetime.timedelta(hours=7))).strftime("%H:%M")
                    if args.since <= clock < args.to:
                        seen.add((at, int(found[1]), int(found[2] or 0), int(found[3])))
    if not seen:
        print("no finished talk in it")
        return
    share = 100 * sum(row[2] for row in seen) / sum(row[1] for row in seen)
    print(f"finished talks {len(seen)}, tokens in each {round(statistics.median(row[1] for row in seen))}, known from before {share:.0f} of a hundred")
    begun = sorted(row[3] for row in seen)
    print(f"to its first word: {round(statistics.median(begun))} ms in the middle, nine in ten {begun[int(0.9 * len(begun))]}")
    print("no verdict, fewer than 20" if len(seen) < 20 else "the bar of 60 holds" if share >= 60 else "the bar of 60 is missed")


if __name__ == "__main__":
    main()
