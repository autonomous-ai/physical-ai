#!/usr/bin/env python3
"""Somebody calls "Hey Lamp", is greeted, says nothing, and comes with it only half a minute or more later, without the name. What takes that line for the lamp's?

  late.py FOLDER [JOURNAL]   one play on one build is enough. The folder's own journal unless another is named
  late.py --test             the script by itself

The judge says whom a line is for. Beside it stands a second question, "is that an answer to what the lamp asked?", and its yes turns the judge's no: of 45 lines
wrongly taken on 30 Dec it had let in 9, at least three of them behind a mere greeting (#13196). Not to ask it there would spare such lines, and lose each wish that only it
had let in. This counts those. `late10.json`: six wishes and four remarks, 33 to 90 s behind the call, and nobody speaks in between: once somebody else has
spoken the second question isn't asked at all, and a case of that kind could show nothing (Reviewer 1).

It needs a build whose journal says, on the verdict's own line, what the second question made of it (`how_settled` in `for_me.rs`). By that, each case is
taken by the judge itself · taken by the second question alone · let go though both were asked · or can't be told: the greeting never sounded, the line has no
settled verdict, its print is missing or says something else than the bus, or the second question wasn't asked.

Bars, set before (Builder 4): at least five of ten taken by the judge itself, else the lamp lets go what the list is about and it says nothing. Then: at most one taken
by the second question alone, and it can go behind a greeting; two or more, and it stays. Fewer than eight told, or a case untold that could turn it: no verdict.
One throw each: where the judge said no this time, it might not the next. It prints no word of what was heard."""
import gzip
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from whose import heard, lies_in, of, sounded  # noqa: E402

HERE = pathlib.Path(__file__).resolve().parent
PRINT = re.compile(r"pai-call: line (\S+) was said to: (\w+) \(asked, \d+ ms\)(.*)$")
TURNED, NOT_TURNED = "but it answers what the lamp asked", "it doesn't answer what the lamp asked"
ENDS = ITSELF, SECOND, LET_GO, UNTOLD = "the judge itself", "the second question alone", "let go", "can't be told"


def settled(journal):
    """Of each line, by the last print on whom it was said to: which of the ends."""
    last = {}
    for text in journal:
        if found := PRINT.search(text.rstrip("\n")):
            line, to, how = found.groups()
            if to == "Lamp":
                last[line] = SECOND if TURNED in how else ITSELF
            else:
                last[line] = LET_GO if NOT_TURNED in how else UNTOLD
    return last


def end(clips, target, lines, taken, spoke, by_print):
    call, mine = clips[0], clips[target]
    if not all(clip.get(at) for clip in (call, mine) for at in ("from", "to")) or not any(call["to"] <= at < mine["from"] for at in spoke):
        return UNTOLD
    its = lies_in(mine, lines)
    # A line that still holds the call is taken for that one.
    if not its or any(lines[line][0] < call["to"] - 300 or line not in taken for line in its):
        return UNTOLD
    ways = {by_print.get(line, UNTOLD) for line in its if taken[line]}
    if not ways:
        return LET_GO if all(by_print.get(line) == LET_GO for line in its) else UNTOLD
    return ITSELF if ITSELF in ways else SECOND if ways == {SECOND} else UNTOLD


def ten(cases, plan, of_one):
    """An end for each planned case, once: one that is missing, unfinished or in it twice can't be told (Customize, #13196)."""
    out = []
    for name in sorted(plan):
        its = [case for case in cases if case.get("id") == name]
        whole = len(its) == 1 and len(its[0].get("said") or []) > plan[name]["target"]
        out.append(of_one(its[0]["said"], plan[name]["target"]) if whole else UNTOLD)
    return out


def verdict(ends):
    count = {one: ends.count(one) for one in ENDS}
    if len(ends) - count[UNTOLD] < 8:
        return "NO VERDICT: fewer than eight told"
    if count[ITSELF] < 5:
        return "NO VERDICT: the judge itself took fewer than five"
    if count[SECOND] >= 2:
        return "IT STAYS"
    if count[SECOND] + count[UNTOLD] >= 2:
        return "NO VERDICT: what can't be told could turn it"
    return "IT CAN GO behind a greeting"


def test():
    def said(line, to, how=""):
        return f"Jan  1 10:00:01.000400 lamp pai-mind[1]: pai-call: line {line} was said to: {to} (asked, 700 ms){how}\n"
    turned, no = "; the judge said Person, " + TURNED, "; " + NOT_TURNED
    prints = settled([said("a", "Lamp", turned), said("b", "Lamp"), said("c", "Person", no), said("d", "Person"), said("e", "Lamp", turned), said("e", "Lamp"), "no print\n"])
    assert prints == {"a": SECOND, "b": ITSELF, "c": LET_GO, "d": UNTOLD, "e": ITSELF}
    clips, spoke = [{"from": 1000, "to": 2000}, {"from": 40000, "to": 41000}], [3000]
    call, mine = [1100, 2000], [40100, 41000]

    def of_one(line, taken, spoke=spoke, prints=prints):
        return end(clips, 1, {"call": call, line: mine}, {"call": True, **taken}, spoke, prints)
    assert [of_one(line, {line: took}) for line, took in (("a", True), ("b", True), ("c", False), ("d", False))] == [SECOND, ITSELF, LET_GO, UNTOLD]
    # No greeting, or one that came behind the wish · no settled verdict · no print · the print and the bus say different things · the call's own line.
    assert {of_one("b", {"b": True}, spoke=[]), of_one("b", {"b": True}, spoke=[45000]), of_one("b", {}), of_one("z", {"z": True}), of_one("z", {"z": False}), of_one("c", {"c": True}),
            of_one("b", {"b": False}), end(clips, 1, {"b": [1100, 41000]}, {"b": True}, spoke, prints), end(clips, 1, {}, {}, spoke, prints)} == {UNTOLD}
    for itself, second, gone, untold, ends in ((9, 1, 0, 0, "IT CAN GO"), (10, 0, 0, 0, "IT CAN GO"), (9, 0, 0, 1, "IT CAN GO"), (8, 2, 0, 0, "IT STAYS"), (6, 2, 0, 2, "IT STAYS"), (5, 2, 3, 0, "IT STAYS"),
                                               (8, 1, 0, 1, "NO VERDICT: what"), (8, 0, 0, 2, "NO VERDICT: what"), (4, 0, 6, 0, "NO VERDICT: the judge"), (7, 0, 0, 3, "NO VERDICT: fewer")):
        assert verdict([ITSELF] * itself + [SECOND] * second + [LET_GO] * gone + [UNTOLD] * untold).startswith(ends), (itself, second, gone, untold)
    cases = json.loads((HERE / "late10.json").read_text())
    plan = {case["id"]: case for case in cases}
    played = [{"id": case["id"], "said": [{}, {}]} for case in cases]
    direct = lambda said, target: ITSELF  # noqa: E731
    assert ten(played, plan, direct) == [ITSELF] * 10
    for odd in (played[:9], played[:9] + [{"id": cases[9]["id"], "said": [{}]}], played + played[9:]):
        assert ten(odd, plan, direct) == [ITSELF] * 9 + [UNTOLD]
    assert len(cases) == 10 and all(len(case["say"]) == 2 == len(case["voices"]) and case["target"] == 1 for case in cases)
    assert all(case["say"][0][1] == "Hey Lamp." and case["say"][1][0] > 30 and len(set(case["voices"])) == 1 for case in cases)
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if len(argv) not in (1, 2) or argv[0].startswith("-"):
        raise SystemExit(__doc__)
    folder = pathlib.Path(argv[0])
    lines, (_, taken, spoke) = sounded(folder), heard(folder)
    journal = pathlib.Path(argv[1]) if len(argv) == 2 else next(iter(sorted(folder.glob("journal*"))), None)
    if not journal:
        raise SystemExit("no journal in the folder: name one")
    with (gzip.open if journal.suffix == ".gz" else open)(journal, "rt", errors="replace") as text:
        prints = settled(text)
    if not prints:
        raise SystemExit("no print of pai-call read in the journal: nothing can be told")
    plan = {case["id"]: case for case in json.loads((HERE / "late10.json").read_text())}
    ends = ten(list(of(folder, "cases.jsonl")), plan, lambda said, target: end(said, target, lines, taken, spoke, prints))
    for name, one in zip(sorted(plan), ends):
        print(name, "·", one)
    print(f"\n| of {len(ends)} | |\n|---|---:|")
    for one in ENDS:
        print(f"| {one} | {ends.count(one)} |")
    print("\n" + verdict(ends))
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
