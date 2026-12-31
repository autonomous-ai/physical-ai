#!/usr/bin/env python3
"""Somebody says "Hey Lamp" and nothing else, while others in the room talk on. Is that known by a question of its own? (31 December, the PM's 8243395965 on #13331, 2)

    URL=... KEY=... python3 -B only_the_name.py      # 152 calls of one word, four at a time: about a minute; our Qwen
    python3 -B only_the_name.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B only_the_name.py --test

`a_name_and_no_more.py` told `caller_words` for how long no word had been added (print 4639): 20 of 20 calls by name alone were known, against 9, but 4 of 20 wishes that broke off were called finished, with their unfinished half left out,
and 5 and 3 of 12 lines that were no call. One question had to say which words are the caller's and whether they are done. Here a second one, `only_the_name.md`, asks only whether there is a call and no more. A yes would make the line
a whole call once no word has been added; with a no all stays as it is, so it can end no wish that it knows for one. All lines are made up.

- `name`    the lamp's name and no more, half of them with others' words in front: yes
- `behind`  the same, with others' words behind it: yes
- `asked`   a whole request: no
- `broken`  a request that breaks off: no
- `nobody`  a lamp is spoken of, or the name was misheard: no

**Bars, set before any call, in each of two rounds:** `name` at least 18 of 20, `behind` at least 9 of 12; `asked` none of 12, `broken` at most 1 of 20, `nobody` none of 12.
What has no clear answer is asked once more; is one still missing then, there is no verdict.
*It can't show* how often others' words behind the call are written into the line on a lamp, nor what becomes of the answer."""
import concurrent.futures
import sys

import a_name_and_no_more as before
from theirs_whole import HERE, asks, waits_for

BEHIND = ["No, the blue one, Tom.", "And then she just left.", "Can you pass me the scissors, Mia?", "We ship on Friday, right?", "I told him twice already.", "Is it still raining out there?"]
KINDS = {"name": 20, "behind": 12, "asked": 12, "broken": 20, "nobody": 12}
YES = ("name", "behind")
BARS = {"name": 18, "behind": 9, "asked": 0, "broken": 1, "nobody": 0}


def rows():
    """(kind, the line, which word is the name)"""
    told = [(kind, line, at) for kind, line, at, _, _ in before.rows() if kind != "fresh"]
    for n in range(12):
        name = before.NAMES[(n * 3 + 1) % 10]
        at = max(at for at, word in enumerate(name.split()) if before.bare(word) == ["lamp"])
        told.append(("behind", f"{name} {BEHIND[n % 6]}", at))
    return told


def messages(row, n):
    return asks((HERE / "only_the_name.md").read_text(encoding="utf-8"), row[1], row[2], n)


def one(call, row, n):
    for _ in range(2):
        try:
            word = call(messages(row, n), 0, 4)[1].strip().strip(".").lower()
        except waits_for.FAULTS:
            continue
        if word in ("yes", "no"):
            return word
    return None


def run(call):
    told, verdicts = rows(), []
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda pair: one(call, pair[1], pair[0]), enumerate(told)))
        fine = True
        for kind, of in KINDS.items():
            yes = sum(row[0] == kind and answer == "yes" for row, answer in zip(told, got))
            fine = fine and (yes >= BARS[kind] if kind in YES else yes <= BARS[kind])
            print(f"round {turn} · {kind}: yes {yes} of {of}")
        for row, answer in zip(told, got):
            if answer != ("yes" if row[0] in YES else "no"):
                print(f"    {row[0]} · {row[1]} · {answer}")
        lost = got.count(None)
        verdicts.append("NO VERDICT" if lost else "HELD" if fine else "MISSED")
        print(f"round {turn} · no answer {lost} · **{verdicts[-1]}**")
    return verdicts


def test():
    import contextlib
    import io
    import json
    before.test()
    told = rows()
    assert {kind: sum(row[0] == kind for row in told) for kind in KINDS} == KINDS and len(told) * 2 == 152
    assert all(before.bare(line.split()[at])[-1] in before.NAME for _, line, at in told)
    of = {json.dumps(messages(row, n)): row[0] for n, row in enumerate(told)}
    assert len(of) == len(told), "no two rows are the same ask"

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(lambda sent, *_: (0.3, says(of[json.dumps(sent)])))
    right = lambda kind: "Yes." if kind in YES else "no"
    assert played(right) == ["HELD"] * 2
    for worse in KINDS:
        assert played(lambda kind: {"Yes.": "no", "no": "yes"}[right(kind)] if kind == worse else right(kind)) == ["MISSED"] * 2, worse
    assert played(lambda kind: "" if kind == "nobody" else right(kind)) == ["NO VERDICT"] * 2


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in KINDS:
            n, row = next((n, row) for n, row in enumerate(rows()) if row[0] == kind)
            print(f"## {kind}\n{messages(row, n)[1]['content']}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
