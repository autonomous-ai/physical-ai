#!/usr/bin/env python3
"""How often does the lamp's ear name an alarm, a scream or breaking glass on a day that had none?

    python3 -B -I alarms_that_were_none.py [--from HH:MM] [--to HH:MM] RECORD...

`ears/classes` has the likeliest five kinds of each window by name, and how sure (`kinds`). Nobody is told of them (Hearing on #13270, 31 December). Before anybody is, half of the question can be
counted on days that lie here: what would it have called out for nothing? The other half, whether it knows a real one on the lamp's microphones, no such day can say.

For each name: in how many windows it stood among the five and in how many it was the first, by how sure; how many times it lasted, a window right behind another being the same time; and in how many of
these the lamp's own voice was there. Set before the first run: more than one time a day of the same alarm at 0.5 and more, standing first, and it can't be told as it is. No clock time is printed."""
import argparse, collections, datetime, importlib.util
from pathlib import Path

spec = importlib.util.spec_from_file_location("voice", Path(__file__).resolve().with_name("voice_among_people.py"))
V = importlib.util.module_from_spec(spec)
spec.loader.exec_module(V)
V.TOPICS += ("ears/classes",)
NAMES = "Smoke detector, smoke alarm", "Fire alarm", "Siren", "Alarm", "Civil defense siren", "Screaming", "Shatter", "Glass"
SURE, SAME_US = (0.1, 0.3, 0.5, 0.7), 3_000_000


def windows(told):
    for _, topic, body in told:
        if topic == "ears/classes" and body.get("status") == "scored":
            yield body["window"], body.get("own_voice"), body.get("kinds") or []


def counted(told):
    """(windows, hours heard, of each name its row)"""
    many, heard_us, rows, last = 0, 0, collections.defaultdict(lambda: {"five": collections.Counter(), "first": collections.Counter(), "times": collections.Counter(), "own": 0}), {}
    before = None
    for window, own, kinds in sorted(windows(told), key=lambda one: (one[0]["capture_epoch"], one[0]["end_us"])):
        many += 1
        here = window["capture_epoch"], window["end_us"]
        if before and before[0] == here[0] and here[1] - before[1] < SAME_US:
            heard_us += here[1] - before[1]
        before = here
        for place, kind in enumerate(sorted(kinds, key=lambda kind: -kind["score"])):
            if kind["name"] not in NAMES:
                continue
            row = rows[kind["name"]]
            for sure in SURE:
                if kind["score"] < sure:
                    continue
                row["five"][sure] += 1
                if place:
                    continue
                row["first"][sure] += 1
                then = last.get((kind["name"], sure))
                if not then or then[0] != here[0] or here[1] - then[1] >= SAME_US:
                    row["times"][sure] += 1
                    row["own"] += sure == 0.5 and own == "present"
                last[(kind["name"], sure)] = here
    return many, heard_us / 3_600_000_000, rows


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--from", dest="begins", default="00:00")
    asks.add_argument("--to", dest="ends", default="24:00")
    asks.add_argument("records", nargs="+")
    args = asks.parse_args()
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, V.ZONE).strftime("%H:%M")
    for n, record in enumerate(args.records, 1):
        many, hours, rows = counted([row for row in V.rows(record) if row[1] == "ears/classes" and args.begins <= clock(row[0]) < args.ends])
        print(f"record {n}: {many} windows, {hours:.1f} hours heard")
        if not many:
            print("  no window with a score: nothing is said")
            continue
        for name in NAMES:
            row = rows.get(name)
            if not row:
                print(f"  {name}: never among the five at {SURE[0]} and more")
                continue
            told = "; ".join(f"at {sure}: {row['five'][sure]} windows, first in {row['first'][sure]}, {row['times'][sure]} times" for sure in SURE)
            print(f"  {name}: {told}; own voice there at 0.5 as it began: {row['own']}" + (": can't be told as it is" if row["times"][0.5] > 1 else ""))


if __name__ == "__main__":
    main()
