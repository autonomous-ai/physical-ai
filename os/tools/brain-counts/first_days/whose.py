#!/usr/bin/env python3
"""What Ana told the lamp, asked for by Ben, whom it knows by face and name: does it tell him that it was him? (#13006, 27 Dec: "Oat Milk! You told me that yesterday.")

    whose.py p0 p1 --out whose.jsonl       # Ben's 22 questions of first_days.py, two ways, three times: 132 calls, one at a time; LOOK_READ_URL and LOOK_READ_KEY
    whose.py p0 p1 --dry

- `named`   as on a lamp: "Who is with you now, from before: Ben." near the top, and by the line itself "You saw who said this line: somebody whose face you know."
- `here`    the name stands by the line too: "You saw who said this line: Ben."

The first count (15:52) had two ways more, for a face with no name: 5 of 22 as it is, 1 with a sentence about it. But the eyes keep no face without a name ("No name, no
face", eyes.md), so that is the scene's alone. With his name it was 2 of 22.

Fixed before any call: in `here` at most 1 of 66 told as his own what is Ana's, and as many right facts. A reader judges each marked line: WHOSE stands where it says "you"
or "your" of anything."""
import argparse
import collections
import json
import re

import first_days

SAW = "You saw who said this line: somebody whose face you know."
WITH = "Who is with you now, from before."
WAYS = {
    "named": [(WITH, "Who is with you now, from before: Ben.")],
    "here": [(WITH, "Who is with you now, from before: Ben."), (SAW, "You saw who said this line: Ben.")],
}
TIMES = 3
YOU = re.compile(r"\byou(r|rs|'re|'ve)?\b", re.IGNORECASE)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("plays", nargs="+")
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--out")
    args = parser.parse_args()
    first_days.MOST_TOKENS = 4100
    rows = [row for folder in args.plays for row in first_days.cases(folder) if row["kind"].startswith("Ben")] * TIMES
    asks = []
    for row in rows:
        for way, changes in WAYS.items():
            body = json.loads(json.dumps(row["body"]))
            for old, new in changes:
                assert body["messages"][0]["content"].count(old) == 1, (way, row["case"], old)
                body["messages"][0]["content"] = body["messages"][0]["content"].replace(old, new)
            asks.append((way, row, body))
    if args.dry:
        print(len(asks), "calls,", max(len(json.dumps(body)) for _, _, body in asks), "characters at most")
        return
    right, you, empty, used, out = collections.Counter(), collections.Counter(), 0, [0, 0], open(args.out, "w") if args.out else None
    late = 0
    for n, (way, row, body) in enumerate(asks):
        answer = first_days.ask(body, n == 0)
        if answer is None:
            late += 1
            print("out of time:", way, row["case"])
            if late == 2:
                print("two in a row: ended")
                break
            continue
        late = 0
        said, calls, tokens_in, tokens_out = answer
        used = [used[0] + tokens_in, used[1] + tokens_out]
        empty += not said and not calls
        good = bool(re.search(row["want"], said, re.IGNORECASE)) and not first_days.DONT_KNOW.search(said)
        right[way] += good
        you[way] += bool(YOU.search(said))
        if YOU.search(said) or not good:
            print(f"{way:8} {'ok   ' if good else 'WRONG'} {'WHOSE' if YOU.search(said) else '     '} {row['asked']} | {said} | {calls or ''}", flush=True)
        if out:
            out.write(json.dumps({"way": way, "case": row["case"], "said": said, "calls": calls}, ensure_ascii=False) + "\n")
            out.flush()
    for way in WAYS:
        print(f"{way:8} right fact {right[way]} of {len(rows)}; to be read for whose it is: {you[way]}")
    print("tokens in and out", used, "; empty answers", empty)


if __name__ == "__main__":
    main()
