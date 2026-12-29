#!/usr/bin/env python3
"""All counts of row 6, "whom it's for", over one day among people. The day is read once; each count gets the hours asked for and says so itself if it falls.

    evening.py --day 2026-12-29 --from 08:02 --to 18:15 BUS.jsonl[.gz]      under two minutes, no model, no words; at most three counts at once

BUS holds {"t": topic, "at": unix ms, "b": body} a line. `world/state` once a second is enough: its list keeps what was said for longer than that."""
import argparse
import concurrent.futures
import datetime
import gzip
import pathlib
import re
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ZONE = datetime.timezone(datetime.timedelta(hours=7))
TOPICS = ("act/request", "act/progress", "mind/decision", "voice/saying", "hearing/line", "call/verdict", "world/state")
ROW = re.compile(r'\{"t": ?"([^"]+)", ?"at": ?(\d+)')


def cut(source, begin, end, to):
    """The hours and the topics asked for: how many rows of each."""
    many = dict.fromkeys(TOPICS, 0)
    with (gzip.open if source.endswith(".gz") else open)(source, "rt", errors="replace") as day, gzip.open(to, "wt", compresslevel=1) as kept:
        for line in day:
            row = ROW.match(line)
            if row and row[1] in many and begin <= int(row[2]) < end:
                many[row[1]] += 1
                kept.write(line)
    return many


def main():
    ask = argparse.ArgumentParser()
    ask.add_argument("--day", required=True)
    ask.add_argument("--from", dest="begin", required=True)
    ask.add_argument("--to", dest="end", required=True)
    ask.add_argument("bus")
    given = ask.parse_args()
    begin, end = (datetime.datetime.fromisoformat(f"{given.day}T{at}").replace(tzinfo=ZONE).timestamp() * 1000 for at in (given.begin, given.end))
    with tempfile.TemporaryDirectory() as folder:
        day = str(pathlib.Path(folder) / "bus.jsonl.gz")
        many = cut(given.bus, begin, end, day)
        print("rows:", ", ".join(f"{topic} {count}" for topic, count in many.items()), flush=True)
        if not many["world/state"] or not many["hearing/line"]:
            sys.exit("no world/state or no hearing/line in these hours: nothing to count")
        counts = {
            "would the lamp's own answer be gone on with, and was the talk open": [HERE.parent / "second_sentence" / "asked_when.py", day],
            "whom a line was taken for, and did the eyes know who said it": [HERE / "eyes_tell.py", day, f"{given.day}T{given.end}"],
            "what eyes and voice said of the lines taken, called and let go": [HERE / "facts.py", day],
            "softer than the caller": [HERE / "softer.py", day],
            "kept quiet as others talked: did they": [HERE / "is_it_true.py", day],
        }

        def run(told):
            done = subprocess.run(["nice", "-n", "15", sys.executable, "-B", "-I", *map(str, told)], capture_output=True, text=True, timeout=600)
            fell = done.stderr.strip().splitlines()[-1:] if done.returncode else []
            return done.stdout.rstrip() + "".join(f"\nTHIS COUNT FELL: {why}" for why in fell or [done.returncode] * bool(done.returncode))

        with concurrent.futures.ThreadPoolExecutor(3) as three:
            for name, text in zip(counts, three.map(run, counts.values())):
                print(f"\n## {name}\n{text}", flush=True)


if __name__ == "__main__":
    main()
