#!/usr/bin/env python3
"""The judge took 4 of 15 television sentences for its own that had only sounded like its name (`asleep_judge.py`, 29 Dec, 0:25): "You know that? Who was
the first person on it?". It is told that it heard its name, and not on which words. Read by itself, the sound up to the name has them: "Yes, you know that?"
for the television, and for a call often the very name that the whole line lost ("Hey Lamp", where the line says "Alan, you can talk to me again").

  asleep_where.py dry     sends nothing: prints one ask of each way
  asleep_where.py [OUT]   114 short calls, one at a time, one round. LOOK_READ_URL, LOOK_READ_KEY and TALK as for `count.py`.

Two ways, else the same to the word: `now`, as in `asleep_judge.py`, and `there`, with one sentence more: what our own reader wrote for the 1.5 s before the
name's first sign and 0.15 s after it. `asleep_where.json`: `tv`, television lines that sounded like the name, and `call`, played "Hey Lamp" lines whose
whole reading lost the name; both from 0.8 on, those from 0.9 on are the ones that open a sleeping lamp's ears.

Bars, before any call: `there` takes at most 1 of the 15 television lines from 0.9 on, and none more than `now` below; of the calls it keeps at least as
many as `now`, less one. One of them missed and it isn't built."""
import json
import os
import pathlib
import sys
import time
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import count  # noqa: E402
from asleep_judge import BEFORE, NAME  # noqa: E402

THERE = 'What was said just then, up to that sound and read by itself: "{there}"\n'


def told(one, way):
    at = 1500 if one["kind"] == "tv" else 300
    fact = THERE.format(there=one["there"]) if way == "there" else ""
    return BEFORE + NAME.format(at=at, score=one["score"]) + fact + f'Just now, somebody said: "{one["words"]}"'


def main(argv):
    data = json.loads((HERE / "asleep_where.json").read_text())
    if argv == ["dry"]:
        print(told(data[-1], "now"), told(data[0], "there"), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, late, out = [], 0, 0
    for at, (one, way) in enumerate((one, way) for one in data for way in ("now", "there")):
        try:
            said, *_ = count.ask(url, key, told(one, way), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, out = late + 1, out + 1
            print("left out:", way, one["words"][:60], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late = 0
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({**one, "way": way, "said": said, "taken": word == "lamp"})
        print("taken " if word == "lamp" else "let go", one["kind"].ljust(5), way.ljust(6), one["score"], one["there"][:28].ljust(29), one["words"][:62].ljust(63), repr(said[:16]), flush=True)
    print("\n| | television, 90 and more | television, 80 to 89 | calls, 90 and more | calls, 80 to 89 |\n|---|---:|---:|---:|---:|")
    for way in ("now", "there"):
        cells = [[row["taken"] for row in rows if row["way"] == way and row["kind"] == kind and (row["score"] >= 90) == sure] for kind in ("tv", "call") for sure in (True, False)]
        print(f"| {way}: taken | " + " | ".join(f"{sum(cell)} of {len(cell)}" for cell in cells) + " |")
    print(f"calls {len(rows)}, left out {out}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
