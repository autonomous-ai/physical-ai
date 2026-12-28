#!/usr/bin/env python3
"""A line is read twice, and where the two readers have different words, nobody knows which was said. The judge of whom it was said to is given the
better one's as a fact today: "Helen, remind me in forty seconds to feed the cat". Told more about it, it only trusts it more (`second_look.py`, 28 Dec,
0 and 1 of 28). Here it is told less: what the two don't have in common stands as [not clear].

  not_clear.py dry      sends nothing: prints lines both ways
  not_clear.py [OUT]    144 short calls, one at a time, 72 with ROUNDS=1. LOOK_READ_URL, LOOK_READ_KEY and TALK as for `count.py`.

Two ways, the question of `for_me_yours.md` to the word in both: `now` and `gap`. `lost` and `theirs` are Hear 2's of `second_look.py`. `near` is the hard
side: somebody else is called by a name like the lamp's, and the quick reader wrote "Hey Lamp" for it, as it did in 17 of 120 (hear-m2, 27 Dec).

Bars, before any call, over two rounds: `lost` kept at least 8 of 28 more than `now`; `theirs` let go at most 1 of 28 fewer; `near` at most 1 of 16 fewer.
One of them missed and it isn't built."""
import difflib
import json
import os
import pathlib
import re
import sys
import time
import urllib.error

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import count  # noqa: E402
from count import AWAY, ONE, TABLE, TWO  # noqa: E402
from second_look import CALL, DESK, LOST, THEIRS  # noqa: E402

NEAR = (
    (TWO, DESK, "voice A", "Hey Lamp, come here a second.", "Hey, Len, come here a second."),
    (TWO, (), "voice A", "Hey Lamp, are you ready to go?", "Hey, Lynn, are you ready to go?"),
    (TWO, TABLE, "voice B", "Hey Lamp, can you pass me the folder?", "Hey, Liam, can you pass me the folder?"),
    (ONE + AWAY, CALL, "voice A", "Hey Lamp, I'll ring you back later.", "Hey, Mom, I'll ring you back later."),
    (TWO + AWAY, (), "voice B", "Hey Lamp, you dropped your badge.", "Hey, ma'am, you dropped your badge."),
    (TWO, TABLE, "voice A", "Hey Lamp, what did they say about Friday?", "Hey, Lance, what did they say about Friday?"),
    (TWO, (), "voice B", "Hey Lamp, how was your weekend?", "Hey, man, how was your weekend?"),
    (TWO + AWAY, DESK, "voice A", "Hey Lamp, do you want a coffee?", "Hey, Helen, do you want a coffee?"),
)
GAP = "[not clear]"


def common(first, better):
    """The better reading, with a gap wherever the quicker one has other words."""
    words = better.split()
    bare = [[re.sub(r"[^\w']", "", word).lower() for word in line.split()] for line in (first, better)]
    out = []
    for kind, _, _, since, until in difflib.SequenceMatcher(None, *bare, autojunk=False).get_opcodes():
        if kind == "equal":
            out += words[since:until]
        elif not out or out[-1] != GAP:
            out.append(GAP)
    return " ".join(out)


def told(case, way):
    view, before, who, first, better = case
    lines = "".join(f'- {at} s ago, {by} said: "{line}"\n' for at, by, line in before) or "- nothing\n"
    return f'{view}Said before, oldest first:\n{lines}Just now, {who} said: "{better if way == "now" else common(first, better)}"'


KINDS = (("lost", LOST), ("theirs", THEIRS), ("near", NEAR))
WAYS = ("now", "gap")


def main(argv):
    if argv == ["dry"]:
        print(told(LOST[0], "now"), "", told(LOST[0], "gap"), "", sep="\n")
        for kind, cases in KINDS:
            print(*(f"{kind:7}{case[4]:58}{common(case[3], case[4])}" for case in cases), sep="\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    asks = [(way, kind, case) for _ in range(count.ROUNDS) for kind, cases in KINDS for case in cases for way in WAYS]
    rows, late, left_out = [], 0, 0
    for at, (way, kind, case) in enumerate(asks):
        try:
            said, *_ = count.ask(url, key, told(case, way), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, left_out = late + 1, left_out + 1
            print("left out:", way, kind, case[4], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late = 0
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"way": way, "kind": kind, "words": case[4], "said": said, "right": (word == "lamp") == (kind == "lost")})
        print("ok " if rows[-1]["right"] else "BAD", way.ljust(4), kind.ljust(7), case[4].ljust(58), repr(said[:16]), flush=True)
    print("\n| | for the lamp, kept | for a person, let go | a name like its own, let go |\n|---|---:|---:|---:|")
    for way in WAYS:
        mine = [[row["right"] for row in rows if (row["way"], row["kind"]) == (way, kind)] for kind, _ in KINDS]
        print(f"| {way} | " + " | ".join(f"{sum(one)} of {len(one)}" for one in mine) + " |")
    print(f"calls {len(rows)}, left out {left_out}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
