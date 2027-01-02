#!/usr/bin/env python3
"""The second and last round of `looks_up_at.py`, which missed (print 4786: 26 and 19 of 36). That one asked our Qwen for tact: would a friend look up at this? This one asks for a fact that two notes show: are they still at what they were at? "Stopped" is what the lamp would look up for.

    URL=... KEY=... python3 -B at_it.py ask ANSWERS.json      # the new lines, two rounds, then the 80 of the first round once: 2 x 52 + 80 = 184 calls of a page and one word, four at a time
    python3 -B at_it.py sheet SHEET.tsv                        # for two markers, as in the first round
    python3 -B at_it.py sum ANSWERS.json FIRST.tsv SECOND.tsv  # the verdict, by the new lines alone
    python3 -B at_it.py --dry · --test

**The new lines (`lines2.json`, 52)** were written by a helper that knew neither the page nor what they're for, only that in some 22 something should be such that somebody at the same desk looks up. The page stood before them. Left out is what begins a thought by another way already: a smile or a laugh, a cheer, a yawn, a stretch, somebody who looks at the lamp, comes or goes.
**Bars, as in the first round and set before any run:** of the lines both markers call "at once" it misses at most 1 in 10 · of those both call "not" it takes at most 1 in 10 for one. Fewer than 15 that both call "at once", more than 13 on which they part, or more than 8 failed: no verdict. The old 80 are told only: their faults were known as this page was written.
If it misses, there is no third.
*It can't show* whether the look sees such a thing, nor how often it comes in a day."""
import json
import pathlib
import sys

import looks_up_at as first

HERE = pathlib.Path(__file__).resolve().parent
PAGE = (HERE / "at_it.md").read_text(encoding="utf-8").rstrip()
OLD = first.LINES
NEW = json.loads((HERE / "lines2.json").read_text(encoding="utf-8"))
yes_or_no = first.word


def asked(_, row):
    return [{"role": "user", "content": PAGE.replace("{before}", first.earlier(row), 1).replace("{now}", row["now"], 1)}]


def word(text):
    """Stopped is a yes, and still a no; a marker's own yes and no stay what they are."""
    says = (text or "").lower().strip(" *.\n").split()
    return {"stopped": True, "still": False}.get(says[0].strip("*.,:")) if says and says[0].strip("*.,:") in ("stopped", "still") else yes_or_no(text)


first.asked, first.word, first.WAYS, first.MOST_PART = asked, word, ("at_it",), 13


def over(lines, rounds):
    first.LINES, first.ROUNDS = lines, rounds


def test():
    import contextlib
    import io
    assert len(NEW) == 52 == len({row["id"] for row in NEW}) and not {row["id"] for row in NEW} & {row["id"] for row in OLD} and all(len(row["before"]) == 3 and row["now"] for row in NEW)
    assert [word(text) for text in ("still", "**Stopped.**", "Still\n\nThey", "yes", "no", "perhaps", "", None)] == [False, True, False, True, False, None, None, None]
    for row in NEW + OLD:
        page = asked("at_it", row)[0]["content"]
        assert row["now"] in page and row["before"][0][1] in page and "{" not in page
    over(NEW, 2)
    right = {row["id"]: n < 20 for n, row in enumerate(NEW)}
    of = lambda says: {f"at_it/{turn}/{key}": [0.1, says(key)] for turn in (0, 1) for key in right}
    assert first.summed(of(lambda key: "stopped" if right[key] else "still"), right, right)[3] == "HELD: at_it"
    assert first.summed(of(lambda _: "still"), right, right)[3] == "MISSED" == first.summed(of(lambda _: "stopped"), right, right)[3]
    assert first.summed(of(lambda _: "still"), right, {key: n < 34 for n, key in enumerate(right)})[3].startswith("no verdict")
    with contextlib.redirect_stdout(io.StringIO()):
        assert len(first.run(lambda _: (0.1, "still"))) == 104
        over(OLD, 1)
        assert len(first.run(lambda _: (0.1, "still"))) == 80
    print("at_it: ok,", len(asked("at_it", NEW[0])[0]["content"]), "letters a page, 184 calls")


if __name__ == "__main__":
    given = sys.argv[1:]
    over(NEW, 2)
    if given == ["--test"]:
        test()
    elif given == ["--dry"]:
        print(asked("at_it", NEW[0])[0]["content"])
    elif given[:1] == ["sheet"] and len(given) == 2:
        first.sheet(given[1])
    elif given[:1] == ["ask"] and len(given) == 2:
        call = lambda messages: first.waits_for.call(messages, 0, 5)
        new = first.run(call)
        print("The new lines:\n")
        first.told(new)
        over(OLD, 1)
        old = first.run(call)
        print("\nThe first round's 80, told only:\n")
        first.told(old)
        pathlib.Path(given[1]).write_text(json.dumps({"new": new, "old": old}, indent=1), encoding="utf-8")
    elif given[:1] == ["sum"] and len(given) == 4:
        first.tell(json.loads(pathlib.Path(given[1]).read_text(encoding="utf-8"))["new"], first.marks(given[2]), first.marks(given[3]))
    else:
        raise SystemExit(__doc__)
