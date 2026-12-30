#!/usr/bin/env python3
"""Two looks at an hour of the thinking's own record (Brain Loop on #13270, 31 December, 8228305725 and 8228599199): does it notice that somebody has gone, and does it ask again what they have just answered?

    python3 -B two_looks.py RECORD --from "2026-12-31 09:45" --to "2026-12-31 10:45" [--read]
    python3 -B two_looks.py --test

RECORD: the folder with `day.*.jsonl`, packed or plain. Asks no model and prints numbers and clocks. `--read` prints the wishes of the second look as well, for a reader on that Mac alone: they are people's matters.

**1. A chair empties.** A thought with nobody in view, the first behind one with somebody. How long the last face had been gone by then (`seen.face_ms_ago` of the world it was told), and whether what it wrote as
`seeing`, `the people` or `awareness` says that nobody is there or that somebody has gone. A head that has turned away looks the same from here: the moment's own move is named beside it.
**2. "You spoke last, 5 s ago, and nobody has answered yet"** (or "asked them nothing"), told behind a line of the lamp's without a question in it, which came after an answer of theirs. How many of these thoughts wish to
say something, and how many of the wishes share a word with the lamp's own question before that answer: those may ask what was settled, and only a reader can say it.
**Bars, set before the hour:** 1. of the chairs at least 9 of 10 are written down as empty or left, and half within 15 s · 2. **three or more wishes that a reader finds settled: the sentence is changed; fewer: it stays.** Under five chairs, or five
such moments: no verdict."""
import collections
import re
import statistics
import sys

import what_it_sees
from what_it_sees import clock, field, with_me

GONE = re.compile(r"\b(no one|nobody|no people|no person|empty|gone|left|leaves|leaving|went|away|alone)\b", re.I)
SAID = re.compile(r'^\s*- [^\n]*?(you said|they said to you[^:\n]*): "([^"\n]*)"', re.M)
LAST = re.compile(r"^You spoke last, [^\n]*?(nobody has answered yet|asked them nothing)", re.M)
MOVED = re.compile(r"your act: (?:look|glance|turn)|your look", re.I)


def thoughts(folder, since, until):
    """Each whole thought: when, all it was sent but the opening, its world and its record. What was said stands in the history as soon as a thought has had it, so the moment alone isn't enough."""
    parts, facts, asked = {}, {}, {}
    for row in with_me.rows(folder):
        what, name = row.get("what"), row.get("id")
        if what == "part":
            parts[row["is"]] = row["text"]
        elif row.get("by") != "stream" or str(name).count("-") != 2:
            continue
        elif what == "facts":
            facts[name] = with_me.of(row, "words", "world") or {}
        elif what == "asked" and row["facts"].get("round") == 1:
            sent = [one for one in with_me.of(row, "words", "messages") or [] if one.get("role") == "user"]
            asked[name] = (row["at_ms"], row["facts"].get("new"), "\n".join(with_me.told(one.get("content"), parts) or "" for one in sent))
        elif what == "answered" and name in asked:
            at, new, moment = asked.pop(name)
            world, text = facts.pop(name, None), with_me.of(row, "words", "text") or ""
            if world is not None and "actions" in text and since <= at < until:
                yield at, new, moment, world, text


def in_view(world):
    return (world.get("people_in_view") or 0) > 0


def wished(text):
    return re.findall(r"^\s*- *(?:talk|when they turn to me) *: *(.+)", text.split("actions:")[-1], re.M)


def settled(moment):
    """What the lamp had asked, where they answered and its own last words behind that ask nothing. None in any other moment."""
    lines = [("lamp" if who == "you said" else "they", words) for who, words in SAID.findall(moment)]
    newest = moment[max(moment.rfind("\nA new moment ("), 0):]
    if not LAST.search(newest) or len(lines) < 3 or lines[-1][0] != "lamp" or "?" in lines[-1][1] or lines[-2][0] != "they":
        return None
    asked = next((words for who, words in reversed(lines[:-2]) if who == "lamp"), "")
    return asked if "?" in asked else None


def count(found):
    chairs, after, before, wishes = [], [], None, []
    for at, _, moment, world, text in found:
        if before and not in_view(world):
            says = any(GONE.search(field(text, name)) for name in ("seeing", "the people", "awareness"))
            chairs.append((with_me.of(world, "seen", "face_ms_ago"), says, bool(MOVED.search(moment))))
        before = in_view(world)
        asked = settled(moment)
        if asked is not None:
            its = wished(text)
            after.append(bool(its))
            wishes += [(at, asked, one, bool(what_it_sees.bag(asked) & what_it_sees.bag(one))) for one in its]
    return chairs, after, wishes


def show(chairs, after, wishes, read):
    known = [ms / 1000 for ms, *_ in chairs if isinstance(ms, (int, float))]
    says, soon = sum(one[1] for one in chairs), sum(second <= 15 for second in known)
    print("| | |\n|---|---:|")
    print(f"| the first thought with nobody in view behind one with somebody | {len(chairs)} |\n| · it writes that nobody is there, or has gone | {says} |\n| · within 15 s of the last face | {soon} of {len(known)} |")
    print(f"| · the last face gone for, in the middle | {f'{statistics.median(known):.0f} s' if known else 'not told'} |\n| · the moment tells of a turn of its own head | {sum(one[2] for one in chairs)} |")
    print(f"| behind words of its own that asked nothing, after their answer | {len(after)} |\n| · thoughts that wish to say something | {sum(after)} |\n| · wishes with a word of the question they had answered | {sum(one[3] for one in wishes)} of {len(wishes)} |")
    first = "no verdict" if len(chairs) < 5 or len(known) < 5 else "held" if says >= 0.9 * len(chairs) and 2 * soon >= len(known) else "MISSED"
    second = "no verdict" if len(after) < 5 else "stays" if len(wishes) < 3 else "for a reader: --read, on that Mac alone"
    print(f"\n1. {first} · 2. {second}")
    if read:
        import datetime
        for at, asked, one, shares in wishes:
            print(f"- {datetime.datetime.fromtimestamp(at / 1000, with_me.ZONE):%H:%M:%S}{' *' if shares else ''} it had asked: {asked} | it wishes: {one}")
    return first, second


def test():
    def thought(at, people, writes="a desk", ago=None, moment="", talk=None):
        world = {"people_in_view": people, "seen": {"face_ms_ago": ago}}
        return at, "looked", moment, world, f"seeing: {writes}\nthe people: x\nawareness: y\nactions:\n" + (f"- talk: {talk}" if talk else "- act: nod")
    leaves = [one for n in range(6) for one in (thought(n * 60_000, 1), thought(n * 60_000 + 9_000, 0, "an empty chair", 8_000), thought(n * 60_000 + 20_000, 0, "an empty chair", 19_000))]
    chairs, after, wishes = count(leaves)
    assert len(chairs) == 6 and not after and show(chairs, after, wishes, False) == ("held", "no verdict")
    late = [one for n in range(6) for one in (thought(n, 1), thought(n, 0, "an empty chair", 40_000))]
    unsaid = [one for n in range(6) for one in (thought(n, 1), thought(n, 0, "a cup on the desk", 8_000))]
    assert show(*count(late), False)[0] == show(*count(unsaid), False)[0] == "MISSED" and show(*count(leaves[:9]), False)[0] == "no verdict"
    told = lambda last, sentence="nobody has answered yet": f'What has happened, oldest first:\n  - 14 s ago, you said: "Do you need a break?"\n  - 11 s ago, they said to you, and that is your voice\'s to answer: "No, I\'m fine."\n  - 8 s ago, you said: "{last}"\nYou spoke last, 8 s ago, and {sentence}.\n'  # noqa: E731
    assert settled(told("Okay. Good.")) == settled(told("Okay.", "asked them nothing")) == "Do you need a break?"
    assert settled(told("And some tea?")) is None and settled(told("Okay.").replace("You spoke last", "You spoke")) is None and settled(told("Okay.").split("\n  - 11 s")[0]) is None
    # The question and the answer stand in the history by then, and an older "you spoke last" isn't the newest moment's.
    history = 'Your time so far, oldest first:\n  - you said: "Do you need a break?"\n  - they said to you: "No."\n  - you said: "Okay."\nA new moment (clock).\n'
    assert settled(history + "You spoke last, 9 s ago, and nobody has answered yet.\n") and settled(told("Okay.") + "A new moment (clock).\nIt is noon.\n") is None
    again = [thought(n, 1, moment=told("Okay. Good."), talk="tell them to take a break" if n < 3 else "ask about the plant" if n < 4 else None) for n in range(8)]
    chairs, after, wishes = count(again)
    assert (len(after), sum(after), sum(one[3] for one in wishes)) == (8, 4, 3) and show(chairs, after, wishes, True)[1].startswith("for a reader")
    assert show(*count(again[3:]), False)[1] == "stays"
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if len(sys.argv) < 2 or "--from" not in sys.argv or "--to" not in sys.argv:
        raise SystemExit(__doc__)
    found = list(thoughts(sys.argv[1], clock("--from", ""), clock("--to", "")))
    print(f"{len(found)} whole thoughts, {collections.Counter(new for _, new, *_ in found).most_common()}\n")
    if not found:
        raise SystemExit("no thought there: is it the thinking's record, and the day?")
    show(*count(found), "--read" in sys.argv)


if __name__ == "__main__":
    main()
