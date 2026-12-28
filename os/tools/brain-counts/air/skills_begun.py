#!/usr/bin/env python3
"""Which skills began by themselves or by somebody's word in a day, how often, and how long after the air had turned? No model, no word of anybody's; nothing is written.

    python3 -B skills_begun.py [--day YYYY-MM-DD] [--from HH:MM] [--to HH:MM] BUS RECORD
    python3 -B skills_begun.py --test

BUS: files or a folder, as for `air_day.py`: any act that names itself as a skill's (`skill:NAME`), in act/request and act/progress.
RECORD: memory's folder with `day.*.jsonl`: every row in which a skill is asked for by name (`"skill": "NAME"`), by who wrote it (`by`, `what`).
**Why:** `air_day.py` found that `stuffy-air` didn't begin within an hour of the air turning. That says something only if this finds other skills in the same files;
none at all means that the reader is blind, and then nothing follows."""
import argparse
import collections
import datetime
import os
import pathlib
import re
import sys

from air_day import ZONE, rows as bus_rows

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "with-me"))
from with_me import rows as record_rows  # noqa: E402

import json  # noqa: E402

BY_ITSELF = re.compile(r'skill:([a-z][a-z0-9-]+)')
ASKED_FOR = re.compile(r'\\*"skill\\*"\s*:\s*\\*"([a-z][a-z0-9-]+)')


def begun(bus, begin, end):
    """Each skill's runs: its acts less than a minute apart are one."""
    last, runs = {}, collections.defaultdict(list)
    for row in sorted((row for row in bus if row["t"].startswith("act/") and begin <= row["at"] < end), key=lambda row: row["at"]):
        for name in set(BY_ITSELF.findall(json.dumps(row["b"]))):
            if row["at"] - last.get(name, float("-inf")) > 60_000:
                runs[name].append(row["at"])
            last[name] = row["at"]
    return runs


def asked(record, begin, end):
    found = collections.Counter()
    for row in record:
        if begin <= row.get("at_ms", 0) < end and row.get("what") != "part":
            for name in set(ASKED_FOR.findall(json.dumps(row))):
                found[name, f"{row.get('by', '?')}: {row.get('what', '?')}"] += 1
    return found


def show(runs, wished):
    clock = lambda at: datetime.datetime.fromtimestamp(at / 1000, ZONE).strftime("%H:%M")
    print("| skill | began | when | asked for in the record |\n|---|---:|---|---|")
    names = sorted({*runs, *(name for name, _ in wished)}, key=lambda name: -len(runs.get(name, [])))
    for name in names:
        whom = ", ".join(f"{by} {n}" for (one, by), n in wished.items() if one == name)
        print(f"| {name} | {len(runs.get(name, []))} | {' '.join(clock(at) for at in runs.get(name, [])[:12])} | {whom or 'never'} |")
    print("\n" + ("**No skill at all: this reader is blind here, and nothing follows.**" if not names else f"{len(names)} skills named. `stuffy-air` began {len(runs.get('stuffy-air', []))} times."))


def test():
    act = lambda at, name: {"t": "act/request", "at": at, "b": {"source": f"skill:{name}"}}
    runs = begun([act(10, "sip-of-water"), act(20_000, "sip-of-water"), act(200_000, "sip-of-water"), act(5, "posture")], 0, 10**9)
    assert {name: len(each) for name, each in runs.items()} == {"sip-of-water": 2, "posture": 1}, runs
    wished = asked([{"at_ms": 5, "by": "stream", "what": "step", "words": {"text": '- task: air {"skill":"stuffy-air"}'}}, {"at_ms": 6, "what": "part", "text": '{"skill":"x-y"}'}], 0, 100)
    assert wished == {("stuffy-air", "stream: step"): 1}, wished
    show(runs, wished)


def main():
    given = argparse.ArgumentParser()
    given.add_argument("files", nargs="*")
    given.add_argument("--from", dest="begin", default="00:00")
    given.add_argument("--to", default="23:59")
    given.add_argument("--day", default="2026-12-28")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if len(given.files) < 2:
        sys.exit(__doc__)
    *bus, record = given.files
    files = [os.path.join(one, name) for one in bus if os.path.isdir(one) for name in sorted(os.listdir(one)) if ".jsonl" in name] + [one for one in bus if os.path.isfile(one)]
    ms = lambda clock: int(datetime.datetime.fromisoformat(f"{given.day}T{clock}").replace(tzinfo=ZONE).timestamp() * 1000)
    begin, end = ms(given.begin), ms(given.to)
    return show(begun(bus_rows(files), begin, end), asked(record_rows(record), begin, end))


if __name__ == "__main__":
    main()
