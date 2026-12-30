#!/usr/bin/env python3
"""The same words at the same moment, and two answers: by its words so far a line is for somebody else, and in the end it's the lamp's. What do the two differ in (Builder 4, #13196, 8210145954)?

    python3 -B two_answers.py JOURNAL BUS                          no model: of every line, the early answer, the last one, and by which question it was turned to the lamp
    URL=... KEY=... MODEL=... python3 -B two_answers.py --ask LINE,LINE,... JOURNAL BUS      those lines' own questions again, TIMES (20) times each, one after the other
    python3 -B two_answers.py --test

By the code of `8aaa132eab` they differ in three things. The early one (`ask_so_far`) asks `for_me.md`. The last one (`ask`) asks `for_me_yours.md`, *and beside it a second question,* `answers.md` or `talks_on.md`: is that the
answer to what the lamp had said, or does it go on with its talk? A yes there takes the line though the first said somebody else (`whom_or_answers`), and the journal says so: "that line answers what the lamp asked".
So the look alone shows which of the two took a line. `--ask` then makes each question again from the record, as `as_it_was_asked.py` and `empty_chair.py` do (Reviewer 1's), and **one counts only if it's as long as the lamp's own, to
the byte.** Asked are: the early wording and the last wording over the same words, and the second question. LINE: the end of its id. No word of a line or an answer is printed.
Set before the run: of the lines that were somebody else's early and the lamp's in the end, more than half turned by the second question alone, and it's that one: not the words, nor chance. By `--ask`: a question that gives one answer in at
least 18 of 20 isn't chance; two wordings that each do and differ, and it's the wording."""
import collections
import os
import re
import sys
import urllib.error

import as_it_was_asked as was
import empty_chair

TIMES = int(os.environ.get("TIMES", "20"))
SO_FAR = re.compile(r"line (\S+), (\d+) words so far, seems for the lamp: .*?(?:, said to: (\w+))?\s*$")
LAST = re.compile(r"line (\S+) was said to: (\w+) \(asked")


def answers(journal):
    """Of each line: its early answers in order, its last one, and whether the second question alone turned it."""
    lines, turned = collections.OrderedDict(), None
    for at, row in enumerate(was.opened(journal)):
        if "pai-mind[" not in row and "pai-mind:" not in row and "pai-call:" not in row:
            continue
        early, last = SO_FAR.search(row), LAST.search(row)
        if was.TAKEN in row:
            turned = at
        elif early:
            lines.setdefault(early[1], {"early": [], "last": None, "turned": False})["early"].append((int(early[2]), (early[3] or "no answer").lower()))
        elif last:
            one = lines.setdefault(last[1], {"early": [], "last": None, "turned": False})
            # Written just before the line's own answer, a few rows at most between them.
            one["last"], one["turned"] = last[2].lower(), last[2] == "Lamp" and turned is not None and at - turned <= 6
            turned = None if one["turned"] else turned
    return lines


def tell(lines, out=print):
    sums = collections.Counter()
    out("| line | words so far: said to | in the end | turned by the second question alone |\n|---|---|---|---|")
    for name, one in lines.items():
        others = [to for many, to in one["early"] if many >= 5 and to not in ("lamp", "no answer")]
        if one["last"] == "lamp":
            sums["lamp", one["turned"], bool(others)] += 1
        if one["last"] == "lamp" and others:
            out(f"| {name.rsplit('-', 1)[-1]} | {', '.join(f'{many}: {to}' for many, to in one['early'])} | {one['last']} | {'yes' if one['turned'] else ''} |")
    out("")
    both, turned = sums["lamp", True, True] + sums["lamp", False, True], sums["lamp", True, True]
    out(f"the lamp's in the end: {sum(many for (last, _, _), many in sums.items() if last == 'lamp')}, of them turned by the second question alone {sum(many for (_, by, _), many in sums.items() if by)}")
    out(f"for somebody else at five words and more, and the lamp's in the end: {both}, turned by the second question alone {turned}: "
        + ("NONE TO SAY IT BY" if not both else "IT'S THE SECOND QUESTION" if 2 * turned > both else "not the second question"))


def several(system, user, late):
    said = collections.Counter()
    for _ in range(TIMES):
        try:
            said[was.ask(system, user) or "no word"] += 1
            late[0] = 0
        except urllib.error.HTTPError as error:
            sys.exit(f"**Ended: refused ({error.code}).**")
        except (OSError, ValueError, KeyError):
            late[0] += 1
            if late[0] == 2:
                sys.exit("**Ended: two in a row had no answer.**")
    return ", ".join(f"{word} {many}" for word, many in said.most_common())


def ask_again(wanted, journal, bus):
    source = was.HERE.parents[3] / "crates/mind/src"
    texts = {name: (source / f"{name}.md").read_text().rstrip() for name in ("for_me", "for_me_yours", "answers")}
    # The words on the lamp that day: this checkout's are others.
    texts["talks_on"] = (was.HERE.parent / "talks_on_8aaa132eab.md").read_text().rstrip()
    its = lambda name: any(name.endswith(f"-{end}") or name.endswith(end) and not name[-len(end) - 1:-len(end)].isdigit() for end in wanted)
    late, users = [0], {}
    for wording in ("for_me", "for_me_yours"):
        for name, _, text, _ in empty_chair.again(journal, bus, texts[wording]):
            if its(name):
                users.setdefault(name, {})[wording] = text
    second = {name: (system, user) for name, system, user, exact, _ in was.made(journal, bus, texts) if exact and its(name)}
    print("| line | the question | as long as the lamp's own | its answers |\n|---|---|---|---|")
    for name, made in users.items():
        short, last = name.rsplit("-", 1)[-1], made.get("for_me_yours")
        rows = [("early, its own words", texts["for_me"], made.get("for_me")), ("the last one", texts["for_me_yours"], last), ("the early wording over the last one's words", texts["for_me"], last)]
        if name in second:
            rows.append(("the second question", *second[name]))
        for what, system, user in rows:
            print(f"| {short} | {what} | {'yes' if user else 'no'} | {several(system, user, late) if user else 'not asked'} |", flush=True)
        if name not in second:
            print(f"| {short} | the second question | – | it didn't turn this line, or couldn't be made again |")


def test():
    import tempfile
    rows = ["pai-call: line b-7-line-30, 5 words so far, seems for the lamp: false (asked, 210 ms), said to: Person",
            "pai-call: line b-7-line-30: that line answers what the lamp asked, though it was given to Person",
            "pai-call: line b-7-line-30 was said to: Lamp (asked, 400 ms)",
            "pai-call: line b-7-line-31, 6 words so far, seems for the lamp: false (asked, 210 ms), said to: Themselves",
            "pai-call: line b-7-line-31 was said to: Lamp (asked, 300 ms)",
            "pai-call: line b-7-line-32, 6 words so far, seems for the lamp: false (asked, 210 ms), said to: Person",
            "pai-call: line b-7-line-32 was said to: Person (asked, 300 ms)",
            "pai-call: line b-7-line-33, 3 words so far, seems for the lamp: no answer (late) (asked, 210 ms)",
            "pai-call: line b-7-line-33 was said to: Lamp (asked, 300 ms)"]
    with tempfile.NamedTemporaryFile("w", suffix=".log") as file:
        file.write("".join(f"Dec 30 11:20:0{n} lamp pai-mind[7]: {row}\n" for n, row in enumerate(rows)))
        file.flush()
        lines = answers(file.name)
    assert [(one["early"], one["last"], one["turned"]) for one in lines.values()] == [([(5, "person")], "lamp", True), ([(6, "themselves")], "lamp", False), ([(6, "person")], "person", False), ([(3, "no answer")], "lamp", False)], lines
    out = []
    tell(lines, out.append)
    text = "\n".join(out)
    assert "the lamp's in the end: 3, of them turned by the second question alone 1" in text and "in the end: 2, turned by the second question alone 1: not the second question" in text, text
    print("test ok")


def main(args):
    if args == ["--test"]:
        return test()
    wanted = args[1].split(",") if len(args) == 4 and args[0] == "--ask" else None
    if len(args) != 2 and not wanted:
        sys.exit(__doc__)
    journal, bus = args[-2:]
    lines = answers(journal)
    if not lines:
        sys.exit("**NO RESULT:** no line's answer in that journal")
    tell(lines)
    if wanted:
        print()
        ask_again(wanted, journal, bus)


if __name__ == "__main__":
    main(sys.argv[1:])
