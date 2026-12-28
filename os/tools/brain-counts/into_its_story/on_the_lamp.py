#!/usr/bin/env python3
"""A short word into the lamp's own answer, and a sentence broken off there: did it wait too long, did it cut anybody off? No model, no lamp.

    python3 -B on_the_lamp.py FOLDER [FOLDER...]     a played `thirty.json`: `cases.jsonl` and `bus.jsonl` or `lamp/hearing_line.jsonl` in each, packed or not

The second thing said in each case is the one looked at, by the line `pai-hear` opened for it. A short word: from its last sound, as it was played, to the end of
its line; none may take more than 2 s. A beginning: its line has to be open still when its rest has been said; closed before, it was cut off, and none may be. A
line in which no words were read, or none at all, is told apart and proves nothing. Bars, the PM's, 28 Dec (#13080): one short word over 2 s, or one beginning
cut, and the piece is out. From contract 0.546 on a line says at a pause how it sounded (`sound.finished`), and that stands beside each: a computer voice may let a
broken-off sentence fall like a whole one, and a cut at a high number is that voice's and says little of people. Prints ids and numbers, never what was heard."""
import base64
import gzip
import json
import os
import sys


def rows(folder, name):
    """Each row of one file of the record, packed or not."""
    path = f"{folder}/{name}"
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as file:
        for text in file:
            try:
                yield json.loads(text)
            except ValueError:
                return  # The last row of a list that still plays.


def told(folder, topic):
    """When and what was said on `topic`: from its own file, or out of the whole bus."""
    own = f"lamp/{topic.replace('/', '_')}.jsonl"
    alone = any(os.path.exists(f"{folder}/{own}{end}") for end in ("", ".gz"))
    for one in rows(folder, own if alone else "bus.jsonl"):
        if "payload_b64" in one:
            if alone or one["header"].get("topic") == topic:
                yield one["header"]["at_unix_ms"], json.loads(base64.b64decode(one["payload_b64"]))
        elif one.get("t") == topic:
            yield one["at"], one["b"]


def lines(folder):
    """Each line of the record: when it was opened, when closed, and whether words were read in it."""
    there = {}
    for at, body in told(folder, "hearing/line"):
        line = there.setdefault(body["line"], {"from": at, "to": None, "words": False, "sounded": []})
        line["words"] |= bool(body.get("words"))
        sure = (body.get("sound") or {}).get("finished")
        if sure is not None:
            line["sounded"].append((body["until_us"], sure))
        if body.get("final") and line["to"] is None:
            line["to"] = at
    return sorted(there.values(), key=lambda line: line["from"])


def main(folders):
    late = cut = shorts = begins = unknown = 0
    for folder in folders:
        heard = lines(folder)
        for case in rows(folder, "cases.jsonl"):
            if len(case["said"]) < 2:
                continue
            second, rest = case["said"][1], case["said"][2] if len(case["said"]) > 2 else None
            line = next((line for line in heard if second["from"] < line["from"] < second["to"] + 1000), None)
            if line is None or not line["words"]:
                unknown += 1
                print(f"{case['id']} | {'no line' if line is None else 'no words read'}: proves nothing")
            elif rest:
                begins += 1
                # The first pause is the one behind the broken-off words.
                sounded = f", by the sound {min(line['sounded'])[1]} of 100" if line["sounded"] else ""
                gone = line["to"] is not None and line["to"] < rest["to"]
                cut += gone
                print(f"{case['id']} | a beginning | " + (f"CUT OFF {line['to'] - second['to']} ms after its last sound" if gone else "one line with its rest") + sounded)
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
