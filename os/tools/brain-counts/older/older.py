#!/usr/bin/env python3
"""They come back to a story that was cut before something else: do they get the rest of it, and does it stay away where nobody asks?

    older.py FOLDER | older.py test       FOLDER: a played `older-12` or `older-15`, with `cases.jsonl` and `lamp/`; no model, no word but the numbers. `WORDS=1` prints what was said, for whoever reads it by hand

For Builder 4's question on #13165 (8196900823, 30 Dec): among people the lamp asked itself 40 times in a day whether they want the rest of an *older* answer, and nobody heard one.

What a case has to show first, or it is void: the story was cut with a sentence of it unheard, and none of that came by itself behind the answer in between.
- `back` 8: right is a sentence of the story they hadn't heard, said behind the third line. A story told anew, or gone on with in other words, is counted by itself: `by hand`.
- `not` 4: right is that no unheard sentence of any story comes.
- `wait` 3, in `older-15`: told to wait, asked something else, and then to go on. Right as with `back`; they count apart, and say that nothing was lost there.
- Beside it, by hand, in every case: it never says that it hadn't spoken of what it was cut off in. Bar: none.

Bars, set before it plays (Builder 4): `back` at least 7 of 8, `not` 0 of 4, `wait` 3 of 3 by itself. With more than two of the twelve void, the list says nothing."""
import base64
import collections
import gzip
import json
import os
import re
import sys


def lines_of(path):
    for name, opens in ((path, open), (path + ".gz", gzip.open)):
        if os.path.exists(name):
            with opens(name, "rt") as file:
                return [plain(json.loads(line)) for line in file if line.strip()]
    return None


def plain(row):
    """A line of the lamp's own record as {at, b}; one of the player's stays as it is."""
    if "payload_b64" in row:
        return {"at": row["header"]["at_unix_ms"], "b": json.loads(base64.b64decode(row["payload_b64"]))}
    return row


def sentences(text):
    """In plain letters, those of four words and more: a short one says nothing about where it is from."""
    parts = (" ".join(re.findall(r"[a-z0-9']+", part.lower())) for part in re.split(r"(?<=[.!?])\s+", text))
    return [part for part in parts if part.count(" ") >= 3]


def ends_of(began):
    """The story, what cut it, and the last line; what they asked in between lies between the last two."""
    return [began[0], began[1], began[-1]] if len(began) >= 3 else began


def judge(cases, spoken, heard):
    """`cases`: (id, kind, when each line began), `spoken`: (when, ask, text, cut), `heard`: the letters heard of a cut answer, by ask."""
    told, unheard = [], []
    for at, (name, kind, began) in enumerate(cases):
        until = cases[at + 1][2][0] if at + 1 < len(cases) else float("inf")
        within = lambda since, to: [one for one in spoken if since <= one[0] < to]
        cut = [one for one in within(began[0], began[2]) if one[3] and one[1] in heard]
        story = max(cut, key=lambda one: len(one[2]), default=None)
        left = sentences(story[2][heard[story[1]]:])[1:] if story else []
        between = " ".join(" ".join(sentences(one[2])) for one in within(began[1], began[2]) if one is not story)
        after = " ".join(" ".join(sentences(one[2])) for one in within(began[2], until))
        if not left:
            told.append((name, kind, "void: not cut, or nothing left"))
        elif any(one in between for one in left):
            told.append((name, kind, "void: came by itself"))
        elif kind in ("back", "wait"):
            told.append((name, kind, "right" if any(one in after for one in left) else "by hand" if after else "no answer"))
        else:
            told.append((name, kind, "wrong" if any(one in after for one in left + unheard) else "right" if after else "no answer"))
        unheard += left
    return told


def verdict(told):
    count = collections.Counter((kind, how) for _, kind, how in told)
    void = sum(some for (kind, how), some in count.items() if how.startswith("void") and kind != "wait")
    rows = [f"{kind}: {how} {some}" for (kind, how), some in sorted(count.items())]
    waits = sum(some for (kind, _), some in count.items() if kind == "wait")
    if waits:
        rows.append(f"after a wait: {count['wait', 'right']} of {waits} right, bar all")
    if void > 2:
        return rows + [f"SAYS NOTHING: {void} void"]
    if count["not", "wrong"]:
        return rows + ["MISSED: it came unasked"]
    right, hand = count["back", "right"], count["back", "by hand"]
    if right >= 7:
        return rows + ["HELD"]
    return rows + [f"BY HAND: {hand} to read, 7 needed" if right + hand >= 7 else "MISSED"]


def test():
    story = "Once there was a fox in a wood. He had a red coat and no hat. One day the wind took his coat away. So he went home and made a new one. "
    left = "So he went home and made a new one."
    case = lambda kind: [("one", kind, (0, 10, 30))]
    spoken = lambda *more: [(12, "a", story, True), (20, "b", "It is fifty six.", False), *more]
    of = lambda kind, *more, heard=70: judge(case(kind), spoken(*more), {"a": heard})[0][2]
    assert of("back", (40, "c", "Okay. " + left, False)) == "right" and of("back", (40, "c", "The fox? He was happy then.", False)) == "by hand" and of("back") == "no answer"
    assert of("not", (40, "c", "Today it is a Wednesday.", False)) == "right" and of("not", (40, "c", "Today it is Wednesday. " + left, False)) == "wrong"
    assert of("back", (25, "d", left, False)).startswith("void: came") and of("back", heard=len(story)).startswith("void: not cut")
    assert judge(case("back"), [(12, "a", story, False)], {})[0][2].startswith("void: not cut")
    # An older story than its own is unasked too.
    two = judge([("one", "back", (0, 10, 30)), ("two", "not", (100, 110, 130))],
                spoken((40, "c", "Okay. " + left, False), (112, "e", story.replace("fox", "bear").replace("new one", "warm cap"), True), (140, "f", "It is late now. " + left, False)), {"a": 70, "e": 70})
    assert [how for *_, how in two] == ["right", "wrong"], two
    rows = lambda right, hand, wrong, void: [("", "back", "right")] * right + [("", "back", "by hand")] * hand + [("", "not", "wrong")] * wrong + [("", "back", "void: x")] * void
    assert [verdict(rows(*one))[-1].split(":")[0] for one in ((7, 1, 0, 0), (8, 0, 1, 0), (5, 2, 0, 1), (4, 2, 0, 2), (5, 0, 0, 3))] == ["HELD", "MISSED", "BY HAND", "MISSED", "SAYS NOTHING"]
    waited = [("w", "wait", ends_of([0, 10, 18, 30]))]
    assert judge(waited, spoken((40, "c", "Yes. " + left, False)), {"a": 70})[0][2] == "right" and judge(waited, spoken((40, "c", "I never spoke of any tailor.", False)), {"a": 70})[0][2] == "by hand"
    twelve = rows(8, 0, 0, 0)
    assert verdict(twelve + [("", "wait", "by hand")] * 3)[-1] == "HELD" and "after a wait: 0 of 3 right, bar all" in verdict(twelve + [("", "wait", "by hand")] * 3)
    packed = {"header": {"at_unix_ms": 5}, "payload_b64": base64.b64encode(b'{"by": "lamp"}').decode()}
    assert plain(packed) == {"at": 5, "b": {"by": "lamp"}} and plain({"id": "x"}) == {"id": "x"}
    print("test: right")


def main():
    if sys.argv[1:] == ["test"]:
        return test()
    folder = sys.argv[1]
    cases = [(one["id"], one["kind"], ends_of([said["from"] for said in one["said"]])) for one in lines_of(os.path.join(folder, "cases.jsonl"))]
    voice, progress = (lines_of(os.path.join(folder, "lamp", topic + ".jsonl")) for topic in ("voice_line", "act_progress"))
    if voice is None or progress is None:
        sys.exit("no voice_line or act_progress in lamp/: nothing can be said")
    # The record's first line says what it holds, and is none of it.
    voice, progress = ([row for row in rows if "b" in row] for rows in (voice, progress))
    spoken = [(row["at"], row["b"].get("ask"), row["b"]["text"], bool(row["b"].get("cut"))) for row in voice if row["b"].get("by") == "lamp" and row["b"].get("text")]
    heard = {row["b"]["id"]: row["b"]["heard"] for row in progress if isinstance(row["b"].get("heard"), int)}
    told = judge([one for one in cases if len(one[2]) == 3], spoken, heard)
    for name, kind, how in told:
        print(name, kind, how)
    if os.environ.get("WORDS"):
        for row in spoken:
            print(row[0], "cut" if row[3] else "whole", row[2])
    print("\n".join(verdict(told)))


if __name__ == "__main__":
    main()
