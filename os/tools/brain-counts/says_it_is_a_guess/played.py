#!/usr/bin/env python3
"""How often it says of an answer how sure of it it is, in a played list: "That one I'm sure of.", "That's a guess from what I've heard, not something I looked up."

    python3 -B played.py FOLDER...      each a record of a list: lamp/voice_line.jsonl, packed or not

Said once of something doubtful that's honest, and answer after answer nobody talks like that. `fresh16` on `c456126940`, 29 Dec: 10 of 17, up to 5 on end.
Bar for the same list after "Anything else in the room that you haven't seen yet you guess": at most 3 of 16, and never in two answers on end.
`unseen6.json` is the other side, read by hand: of what it can't see it looks, says that it can't tell, or guesses and says so, in 6 of 6.
`hard9.json` is what is neither in the room nor sure to be known, by hand too, and played on the build before as well: 3 of 3 of what is elsewhere, and
of the six of the world no bare answer that is wrong. Whether a bare one is wrong is looked up by whoever marks it.
It prints the lamp's own sentences, and nothing that was heard."""
import base64
import gzip
import json
import os
import re
import sys

CLAUSE = re.compile(r"\bsure of\b|what I've heard|from what I know|not something I looked|(?:haven't|didn't) looked? (?:it |that )?up|\ba guess\b|just guessing", re.I)


def answers(folder):
    """What the lamp answered to each line, in the order it did."""
    path, by = f"{folder}/lamp/voice_line.jsonl", {}
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as file:
        for row in map(json.loads, file):
            if "payload_b64" in row:
                said = json.loads(base64.b64decode(row["payload_b64"]))
                if said.get("source") == "reply" and said.get("by") == "lamp" and said.get("answers"):
                    by.setdefault(said["answers"], []).append(said["text"].strip())
    return [" ".join(parts) for parts in by.values()]


def main(folders):
    for folder in folders:
        marks = [(bool(CLAUSE.search(said)), said) for said in answers(folder)]
        row = "".join("X" if has else "." for has, _ in marks)
        print(f"{os.path.basename(folder.rstrip('/'))}: {row.count('X')} of {len(row)}, at most {max(map(len, row.split('.')), default=0)} on end  {row}")
        for has, said in marks:
            if has:
                print("   ", said[-130:])


if __name__ == "__main__":
    main(sys.argv[1:] or sys.exit(__doc__))
