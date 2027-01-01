#!/usr/bin/env python3
"""How often two pictures both had somebody come of whom no sense knew, and whether the world had anybody there: over an empty room each such find is a dream.

    python3 -B by_two.py RUN...       a RUN is a record: a folder with a file for each topic (`world_state.jsonl`, also .gz or .xz), or one file with all
    python3 -B by_two.py --test

It prints counts and seconds, no word of what a look said."""
import base64
import gzip
import json
import lzma
import os
import re
import sys
import tempfile

OPENS = {".gz": gzip.open, ".xz": lzma.open}
TOPIC = "world/state"


def said(run):
    paths = [run] if os.path.isfile(run) else [os.path.join(run, "world_state.jsonl" + end) for end in ("", ".gz", ".xz")]
    for path in paths:
        if os.path.exists(path):
            with OPENS.get(os.path.splitext(path)[1], open)(path, "rt") as rows:
                try:
                    for row in rows:
                        if f'"{TOPIC}"' in row[:600] and '"payload_b64"' in row:
                            row = json.loads(row)
                            yield row["header"]["at_us"], json.loads(base64.b64decode(row["payload_b64"]))
                except EOFError:  # a record that is still being written, or was cut off
                    pass


def count(run):
    """Each find of somebody that no sense bears out, once: seconds from the record's beginning, by two pictures or by one, came or not, anybody there by the world."""
    first, last, finds = None, None, {}
    for at, body in said(run):
        first, last = first or at, at
        for entry in (body.get("happened") or {}).get("entries") or ():
            find = entry.get("found") or {}
            if find.get("who") and find.get("unseen") and entry.get("n") not in finds:
                here = (body.get("here") or {}).get("someone")
                came = bool(re.search(r"\bcame\b", find.get("what") or ""))
                finds[entry["n"]] = ((at - first) / 1e6, bool(find.get("twice")), came, here)
    return ((last or 0) - (first or 0)) / 3.6e9, list(finds.values())


def shown(run):
    hours, finds = count(run)
    both = [one for one in finds if one[1]]
    print(f"{os.path.basename(os.path.normpath(run))}: {hours:.2f} h · somebody by a look, and no sense knew: {len(finds)} · by two pictures {len(both)}, of them came {sum(one[2] for one in both)}")
    for at, _, came, here in both:
        print(f"  {at:8.0f} s · {'came' if came else 'left'} · the world then: {({True: 'somebody there', False: 'nobody there'}).get(here, 'not said')}")


def test():
    def row(at, someone, *finds):
        entries = [{"n": n, "kind": "found", "found": {"who": True, "unseen": unseen, "twice": twice, "what": what}} for n, unseen, twice, what in finds]
        body = {"here": {"someone": someone}, "happened": {"entries": entries}}
        return json.dumps({"header": {"topic": TOPIC, "at_us": at}, "payload_b64": base64.b64encode(json.dumps(body).encode()).decode()})

    a, b, c = (1, True, True, "came, an arm"), (2, True, False, "came, a coat"), (3, False, False, "left, somebody")
    with tempfile.TemporaryDirectory() as folder:
        with gzip.open(os.path.join(folder, "world_state.jsonl.gz"), "wt") as out:
            out.write("\n".join([row(1_000_000, False), row(3_000_000, False, a), row(4_000_000, True, a, b, c)]))
        _, finds = count(folder)
    assert finds == [(2.0, True, True, False), (3.0, False, True, True)], finds
    print("by_two: every test is as it should be")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) > 1:
        for one in sys.argv[1:]:
            shown(one)
    else:
        sys.exit(__doc__)
