#!/usr/bin/env python3
"""What the world as the one truth costs the lamp itself: the board's load (`board/state`), and how often and how long `world/state` is said.

    python3 -B board_load.py [--from HH:MM] [--to HH:MM] RUN...        a RUN is a folder of a record, one file for each topic
    python3 -B board_load.py --test

Two nights beside each other show whether a head asks more of the board than the one before. `cpu_load` is the board's own number: how much work waits, for each processor, so 1.0 is a full board. It's
of all programs: which one it is this doesn't say. It prints counts and numbers alone, nothing of what the world says."""
import argparse
import base64
import datetime
import gzip
import json
import lzma
import os
import re
import sys
import tempfile

AT = re.compile(r'"at_unix_ms":(\d+)')
BODY = '"payload_b64":"'


def rows(run, topic):
    """Each row of `topic` in `run`: when, by the lamp's clock, and its body as it was sent, still in base64. The first line of a file only names the topic."""
    name = os.path.join(run, topic.replace("/", "_") + ".jsonl")
    for path, opens in ((name, open), (name + ".gz", gzip.open), (name + ".xz", lzma.open)):
        if not os.path.exists(path):
            continue
        with opens(path, "rt") as lines:
            try:
                for line in lines:
                    at, start = AT.search(line, 0, 600), line.find(BODY)
                    if at and start > 0:
                        yield int(at[1]), line[start + len(BODY):line.rfind('"')]
            except EOFError:  # a record that is still being written, or was cut off
                return


def shares(numbers):
    numbers = sorted(numbers)
    return [numbers[min(len(numbers) - 1, int(len(numbers) * part))] for part in (0.5, 0.9, 0.99)]


def within(rows, since, until):
    for at, body in rows:
        clock = datetime.datetime.fromtimestamp(at / 1000).strftime("%H:%M")
        if (not since or not until or since <= until) and (since or "") <= clock < (until or "99") or since and until and since > until and (clock >= since or clock < until):
            yield at, body


def one(run, since=None, until=None):
    loads = [json.loads(base64.b64decode(body)).get("cpu_load") for _, body in within(rows(run, "board/state"), since, until)]
    loads = [load for load in loads if load is not None]
    said, sent, seconds, last = 0, 0, 0.0, None
    for at, body in within(rows(run, "world/state"), since, until):
        said, sent = said + 1, sent + len(body) * 3 // 4
        # It's said once a second at least: a longer gap is a world that wasn't there, or a record with a hole.
        if last is not None and 0 <= at - last <= 5000:
            seconds += (at - last) / 1000
        last = at
    return {"readings": len(loads), "load": shares(loads) if loads else None, "over 1": sum(load > 1 for load in loads),
            "said": said, "a second": said / seconds if seconds else None, "bytes": sent // said if said else None, "hours": seconds / 3600}


def shown(run, got):
    print(os.path.basename(os.path.normpath(run)))
    if got["load"]:
        print("  the board's load     middle {:.2f} · nine in ten under {:.2f} · 99 in 100 under {:.2f}".format(*got["load"]) + f" · over 1: {got['over 1']} of {got['readings']}")
    if got["a second"]:
        print(f"  world/state          {got['a second']:.1f} times a second · {got['bytes']:,} bytes each · {got['a second'] * got['bytes'] / 1000:.0f} kB a second · {got['hours']:.1f} h, {got['said']:,} in all")


def test():
    start = int(datetime.datetime(2026, 12, 30, 23, 59, 50).timestamp() * 1000)

    def row(topic, at, body):
        return json.dumps({"header": {"topic": topic, "at_unix_ms": at}, "payload_b64": base64.b64encode(body).decode()}, separators=(",", ":"))

    with tempfile.TemporaryDirectory() as run:
        with open(os.path.join(run, "board_state.jsonl"), "w") as out:
            print('{"topic":"board/state"}', *(row("board/state", start + 5000 * n, json.dumps({"cpu_load": load}).encode()) for n, load in enumerate((0.5, 0.6, 1.2, 0.7))), sep="\n", file=out)
        with gzip.open(os.path.join(run, "world_state.jsonl.gz"), "wt") as out:
            # Twice a second for ten seconds, then nothing for a minute, then ten seconds more.
            print('{"topic":"world/state"}', *(row("world/state", start + at, b"x" * 300) for at in [*range(0, 10_001, 500), *range(70_000, 80_001, 500)]), sep="\n", file=out)
        got = one(run)
        assert got["readings"] == 4 and got["load"] == [0.7, 1.2, 1.2] and got["over 1"] == 1, got
        assert got["said"] == 42 and got["bytes"] == 300 and 2.0 <= got["a second"] <= 2.1, got  # the minute without a word isn't counted
        assert one(run, "23:00", "00:00")["readings"] == 2, "the night's end over midnight"
        assert one(run, "23:00", "01:00")["readings"] == 4
        assert one(os.path.join(run, "none"))["load"] is None
    print("board_load: every test is as it should be")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--from", dest="since")
    parser.add_argument("--to", dest="until")
    parser.add_argument("--test", action="store_true")
    parser.add_argument("runs", nargs="*")
    asked = parser.parse_args()
    if asked.test:
        sys.exit(test())
    for run in asked.runs:
        shown(run, one(run, asked.since, asked.until))
