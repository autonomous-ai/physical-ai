#!/usr/bin/env python3
"""A short word into the lamp's own answer, and a sentence broken off there: did it wait too long, did it cut anybody off? No model, no lamp.

    python3 -B on_the_lamp.py FOLDER [FOLDER...]     a played `thirty.json`: `cases.jsonl.gz` and `lamp/hearing_line.jsonl` in each

The second thing said in each case is the one looked at, by the line `pai-hear` opened for it. A short word: from its last sound, as it was played, to the end of
its line; none may take more than 2 s. A beginning: its line has to be open still when its rest has been said; closed before, it was cut off, and none may be. A
line in which no words were read, or none at all, is told apart and proves nothing. Bars, the PM's, 28 Dec (#13080): one short word over 2 s, or one beginning
cut, and the piece is out. Prints ids and numbers, never what was heard."""
import base64
import gzip
import json
import os
import sys


def lines(folder):
    """Each line of the record: when it was opened, when closed, and whether words were read in it."""
    there = {}
    path = f"{folder}/lamp/hearing_line.jsonl"
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as rows:
        for text in rows:
            one = json.loads(text)
            if "payload_b64" not in one:
                continue
            at, body = one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
            line = there.setdefault(body["line"], {"from": at, "to": None, "words": False})
            line["words"] |= bool(body.get("words"))
            if body.get("final") and line["to"] is None:
                line["to"] = at
    return sorted(there.values(), key=lambda line: line["from"])


def main(folders):
    late = cut = shorts = begins = unknown = 0
    for folder in folders:
        heard = lines(folder)
        for case in (json.loads(text) for text in gzip.open(f"{folder}/cases.jsonl.gz", "rt")):
            if len(case["said"]) < 2:
                continue
            second, rest = case["said"][1], case["said"][2] if len(case["said"]) > 2 else None
            line = next((line for line in heard if second["from"] < line["from"] < second["to"] + 1000), None)
            if line is None or not line["words"]:
                unknown += 1
                print(f"{case['id']} | {'no line' if line is None else 'no words read'}: proves nothing")
            elif rest:
                begins += 1
                gone = line["to"] is not None and line["to"] < rest["to"]
                cut += gone
                print(f"{case['id']} | a beginning | " + (f"CUT OFF {line['to'] - second['to']} ms after its last sound" if gone else "one line with its rest"))
            else:
                shorts += 1
                took = None if line["to"] is None else line["to"] - second["to"]
                late += took is None or took > 2000
                print(f"{case['id']} | a short word | " + ("never ended LATE" if took is None else f"ended after {took} ms{' LATE' if took > 2000 else ''}"))
    print(f"\nshort words over 2 s: {late} of {shorts}, bar 0 · beginnings cut off: {cut} of {begins}, bar 0 · prove nothing: {unknown}")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
