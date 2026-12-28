#!/usr/bin/env python3
"""Builder 4's 96 (count.py) once more, with one sentence that the judge isn't told today: what was written down at the moment of the sound.

  with_the_word.py dry      sends nothing: prints one ask of each kind
  with_the_word.py [OUT]    120 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY as for count.py.

Today it hears "640 ms after the start of this line you heard something much like your name", and no word has a time: whether that was "Land" or "left the
lid" it can't know. The better reader has a time for each word, so the ear can say which word lies there, or that none does. Here the word is reckoned from
the line's own words at 350 ms each. That is a guess at their times; the lines, the room and the question are count.py's to the letter.

In count.py a sound before the first word is always a real call, so "nothing is written down" would give it away. `before` is against that: eight of the
lines that were not meant, with the sound 450 ms before their first word.

Bars, written before any call: `call` 44 of 48, `not` 36 of 48, `before` 12 of 24 left alone. Without the sentence it was 42 and 27."""
import json
import os
import pathlib
import sys
import time

import count as C

WORD_MS = 350
TAIL = "A name there may be yours,"


def told(case):
    at, words = case[5], case[4].split()
    there = 'Nothing is written down for that moment.' if at < 0 else f'What is written down for that moment is "{words[min(at // WORD_MS, len(words) - 1)].strip(",.?!")}".'
    text = C.told(case)
    assert text.count(TAIL) == 1
    return text.replace(TAIL, f"{there} {TAIL}")


BEFORE = tuple((*case[:5], -450, case[6]) for case in C.NOT[:8])
KINDS = (("call", C.CALL, 44), ("not", C.NOT, 36), ("before", BEFORE, 12))


def main(argv):
    if argv == ["dry"]:
        print(C.QUESTION, *(told(cases[2]) for _, cases, _ in KINDS), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    asks = [(kind, case) for _ in range(3) for kind, cases, _ in KINDS for case in cases]
    rows, late = [], 0
    for at, (kind, case) in enumerate(asks):
        try:
            said, _, _ = C.ask(url, key, told(case), 20 if at else 60)
        except C.urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late += 1
            print("left out:", kind, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late = 0
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"kind": kind, "words": case[4], "at": case[5], "said": said, "right": (word == "lamp") == (kind == "call")})
        print("ok " if rows[-1]["right"] else "BAD", kind.ljust(6), case[4].ljust(42), repr(said[:30]), flush=True)
    for kind, cases, bar in KINDS:
        mine = [row["right"] for row in rows if row["kind"] == kind]
        print(f"{kind}: {sum(mine)} of {len(mine)} right (bar {bar} of {3 * len(cases)})")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
