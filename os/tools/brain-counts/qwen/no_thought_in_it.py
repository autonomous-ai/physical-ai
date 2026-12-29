#!/usr/bin/env python3
"""106 of 1,474 whole thoughts of a morning hour had no thought in them (`what_it_sees.py`, 29 Dec, 23:19), though the lamp is told to write "nothing" where there is nothing to say. What do those records look like?

    python3 -B no_thought_in_it.py RECORD [--from "2026-12-29 08:02"] [--to "2026-12-29 09:01"]        RECORD: the folder with `day.*.jsonl`
    python3 -B no_thought_in_it.py --test

No model is asked, and no word is printed: the record's own heads by name, and counts. A record without a thought is, by the first that holds:
- *the head is there and empty* · *its words stand on the line behind the head* · *another head in its place*: the line between `awareness` and `attending` has a head that isn't the record's own
- *cut out*: `awareness` and `attending` are there and nothing between · *begins later or ends sooner*: one of those two is missing as well · *no head of the record at all*
Beside it whether it was asked what it wants to do or only thought, and whether any action came with it.

**Set before the run:** one kind with half of them or more, from twenty on: that's looked at in how it's asked for or read. None: it's said how many there are, beside the number of new thoughts, and left."""
import collections
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "with-me")]
import what_it_sees  # noqa: E402

HEADS = ("seeing", "listening", "the people", "the mood", "awareness", "thought", "attending", "habits", "action selection", "learning", "my notes", "actions")
EMPTY, BEHIND, OTHER, OUT, PART, NONE = KINDS = ("the head is there and empty", "its words stand on the line behind the head", "another head in its place", "cut out", "begins later or ends sooner", "no head of the record at all")


def heads(text):
    """[(head or None, whether anything stands behind it)] of each line that isn't blank, by the program's own reading of a label."""
    out = []
    for line in text.splitlines():
        if not line.strip():
            continue
        label, colon, rest = re.sub(r"^[.)]*", "", line.strip().lstrip("-*#0123456789")).strip().partition(":")
        name = re.sub(r"[_-]", " ", label.strip().strip("*").lower()) if colon else None
        out.append((name if name in HEADS else None, bool(rest.strip().strip("*").strip()), bool(colon)))
        if name == "actions":
            break
    return out


def kind(text):
    its = heads(text)
    names = [name for name, *_ in its]
    if "thought" in names:
        n = names.index("thought")
        return BEHIND if n + 1 < len(its) and its[n + 1][0] is None else EMPTY
    if not any(names):
        return NONE
    if "awareness" not in names or "attending" not in names:
        return PART
    between = its[names.index("awareness") + 1:names.index("attending")]
    return OTHER if between else OUT


def count(found):
    out, missing, whole = collections.defaultdict(lambda: [0, 0, 0]), collections.Counter(), 0
    for _, _, moment, _, _, text, _ in found:
        whole += 1
        if what_it_sees.field(text, "thought"):
            continue
        its = out[kind(text)]
        its[0] += 1
        its[1] += "You have weighed all that came" not in moment
        its[2] += bool(re.search(r"^- *[a-z_ ]+ *: *(?!none\b).+", re.split(r"(?im)^\W*actions\W*:", text)[-1], re.M)) if re.search(r"(?im)^\W*actions\W*:", text) else 0
        missing.update(name for name in HEADS if name not in [name for name, *_ in heads(text)])
    return out, missing, whole


def tell(out, missing, whole):
    total = sum(its[0] for its in out.values())
    print(f"{total} of {whole} whole thoughts without a thought\n\n| such a record | how many | it was asked what it wants | with an action |\n|---|---:|---:|---:|")
    for name in KINDS:
        print(f"| {name} | " + " | ".join(map(str, out[name] if name in out else (0, 0, 0))) + " |")
    print("\nheads that are missing in them: " + (" · ".join(f"{name} {n}" for name, n in missing.most_common()) or "none"))
    top = max(out.items(), key=lambda one: one[1][0], default=None)
    print("\n" + ("fewer than twenty: too few" if total < 20 else f"looked at: {top[0]}" if top[1][0] * 2 >= total else "no one kind has half: said, and left"))


def test():
    record = lambda thought, rest="": f"seeing: x\nlistening: nothing\nthe people: none\nthe mood: still\nawareness: x\n{thought}attending: nothing\nhabits: nothing\naction selection: nothing\nlearning: nothing\nmy notes: x\nactions: none{rest}"
    for text, told in ((record("thought:\n"), EMPTY), (record("**thought:** **\n"), EMPTY), (record("thought:\nis it full\n"), BEHIND), (record("wondering: is it full\n"), OTHER), (record("is it full\n"), OTHER), (record(""), OUT),
                       ("seeing: x\nlistening: nothing\nactions: none", PART), ("I see a cup.", NONE)):
        assert kind(text) == told and not what_it_sees.field(text, "thought"), (told, kind(text))
    found = [(0, "clock", "", "", {}, record("thought: a cup\n"), 9), (0, "clock", "You have weighed all that came", "", {}, record("thought:\n"), 9), (0, "clock", "", "", {}, record("").replace("actions: none", "actions:\n- act: nod"), 9)]
    out, missing, whole = count(found)
    assert dict(out) == {EMPTY: [1, 0, 0], OUT: [1, 1, 1]} and missing == {"thought": 1} and whole == 3, (dict(out), missing)
    tell(out, missing, whole)
    tell({EMPTY: [30, 2, 0], OUT: [9, 9, 9]}, missing, 400)
    print("ok")


if __name__ == "__main__":
    if "--test" in sys.argv:
        test()
    else:
        tell(*count(what_it_sees.thoughts(sys.argv[1], what_it_sees.clock("--from", "2026-01-01 00:00"), what_it_sees.clock("--to", "2099-01-01 00:00"))))
