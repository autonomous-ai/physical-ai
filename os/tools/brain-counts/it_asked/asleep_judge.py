#!/usr/bin/env python3
"""A sure sound of its name opens the sleeping lamp's ears, and then the words decide (0.543). Do they, with the sentence that woke it and the sure sound both
in front of the judge? In the hour of television of 28 Dec the sound alone woke it 15 times, and the judge had neither.

  asleep_judge.py dry     sends nothing: prints one ask of each kind
  asleep_judge.py [OUT]   90 short calls, one at a time, one round. LOOK_READ_URL, LOOK_READ_KEY and TALK as for `count.py`.

The question is `for_me_yours.md` to the word, and the sentence about the name that of `for_me.rs`, with the score of that very sound. `asleep_judge.json`
holds what our own reader wrote: `tv` the 15 television lines that woke it, `short` to 3 s after the name and `long` to 9 s (made-up lines, computer voices),
`calls` 60 played "Hey Lamp" lines whose sound was just as sure. Eyes shut, and the last thing said before it slept is the same for all.
A line with "Lamp" written after a greeting is a call without asking, so the calls without it are counted apart: only they need the judge.

Bars, before any call: of the television, short and long each, at most 1 of 15 taken (the PM's: one waking in the hour); of the 11 calls whose name is
written wrongly at least 9 kept."""
import json
import os
import pathlib
import re
import sys
import time
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import count  # noqa: E402

BEFORE = ("Your camera is shut, so you can't see who is here.\nSaid before, oldest first:\n"
          '- 640 s ago, voice A said: "Hey Lamp, go to sleep."\n- 637 s ago, you said: "Okay. Night night."\n')
NAME = ("{at} ms after the start of this line you heard something much like your name: {score} of 100, and from 90 you are sure. "
        "A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours.\n")


def told(at, score, words):
    return BEFORE + NAME.format(at=at, score=score) + f'Just now, somebody said: "{words}"'


def main(argv):
    data = json.loads((HERE / "asleep_judge.json").read_text())
    asks = [(kind, told(1500, one["score"], one[kind]), one[kind]) for one in data["tv"] for kind in ("short", "long")]
    asks += [("call" if re.search(r"\blam[pb]?\b", one["got"], re.I) else "call, name wrong", told(300, one["score"], one["got"]), one["got"]) for one in data["calls"]]
    if argv == ["dry"]:
        print(asks[0][1], asks[-1][1], sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, late, out = [], 0, 0
    for at, (kind, text, words) in enumerate(asks):
        try:
            said, *_ = count.ask(url, key, text, 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, out = late + 1, out + 1
            print("left out:", kind, words[:60], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late = 0
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"kind": kind, "words": words, "said": said, "taken": word == "lamp"})
        print("taken " if rows[-1]["taken"] else "let go", kind.ljust(17), words[:90].ljust(90), repr(said[:16]), flush=True)
    for kind in ("short", "long", "call, name wrong", "call"):
        mine = [row["taken"] for row in rows if row["kind"] == kind]
        print(f"| {kind} | taken {sum(mine)} of {len(mine)} |")
    print(f"calls {len(rows)}, left out {out}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
