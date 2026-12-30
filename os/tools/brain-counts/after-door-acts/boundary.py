"""Make synthetic inputs for the evening act reader. Run with Python 3 and a new directory.

Use either rec (recorder rows) or bus (compact rows). Each directory contains the
same two files in time order. Never feed both representations into one count.
The times are synthetic. No recording, credentials, model or device needed.
"""

import argparse
import base64
import collections
import json
from pathlib import Path

REQUEST = "act/request"
PROGRESS = "act/progress"
BASE_MS = 1798650000000


def request(n, kind="body"):
    return REQUEST, {"id": f"step-{n}", "from": "thought",
                     "action": {"kind": kind, "what": "nod" if kind == "body" else "test"}}


def progress(n, status, **fields):
    return PROGRESS, {"id": f"step-{n}", "status": status, "kind": "move", "what": "move.nod", **fields}


def samples():
    # The first end belongs to an ask before the window. All moves have the
    # same name and finish out of order, so only their IDs distinguish them.
    yield "01", [
        progress(0, "done"),
        request(1), progress(1, "started"),
        request(2), progress(2, "waits", began=False),
        request(3), progress(3, "failed", why="unavailable"),
        request(4, "note"),
        progress(2, "stopped", began=False, by="gate"),
    ]
    yield "02", [
        progress(1, "done"),
        request(5), progress(5, "started"),
    ]


def write(folder):
    folder.mkdir()
    for name in ("rec", "bus"):
        (folder / name).mkdir()
    seq = collections.Counter()
    asked = {}
    tick = 0
    for part, events in samples():
        path = part + ".jsonl"
        with (folder / "rec" / path).open("x") as raw, (folder / "bus" / path).open("x") as compact:
            for topic, body in events:
                tick += 1
                ms = tick * 100
                us = ms * 1000
                body["at_us"] = us
                if topic == REQUEST:
                    asked[body["id"]] = ms
                else:
                    body["took_ms"] = ms - asked.get(body["id"], 0)
                seq[topic] += 1
                header = {"topic": topic, "source": "test", "boot": "b1", "seq": seq[topic],
                          "at_us": us, "at_unix_ms": BASE_MS + ms}
                encoded = base64.b64encode(json.dumps(body).encode()).decode("ascii")
                print(json.dumps({"header": header, "payload_b64": encoded, "n": tick}, separators=(",", ":")), file=raw)
                print(json.dumps({"t": topic, "at": BASE_MS + ms, "b": body}, separators=(",", ":")), file=compact)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    write(parser.parse_args().folder)
