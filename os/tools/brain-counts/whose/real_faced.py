#!/usr/bin/env python3
"""Lines people really said beside the test lamp on 29 and 30 Dec: does the judge know better whom each was for, once it's told that somebody was facing the lamp as it was said? (the PM, #13270, 8226050437, 1)

  real_faced.py ASKS.json --test     no model
  real_faced.py ASKS.json OUT.json   four short calls a line, one at a time. LOOK_READ_URL and LOOK_READ_KEY from the environment

ASKS holds people's words and stays on its Mac, as OUT does; printed are numbers and the lines' numbers. For each line the judge's whole question as the lamp made it that day, put together from the record and
held against the size the journal gives (`off`: by how many bytes it differs, 15 at most). `told` has one line more: "Somebody was facing you as it was said." That's `faced` as the contract has it: someone was, whoever
it was and whoever the line was for. Not "they were facing you": who spoke isn't known there. Where the judge was told already how the one who spoke stood, the fact says nothing new and the question stays as it was.
Groups:
  waits   let go, and somebody waited for a word (Reviewer 4, 8225996906): four. One of them was told already that the speaker faced it, and is asked the same both ways
  theirs  let go and rightly: not said to it, or said to it to tell that they were talking to somebody else
  aside   let go: a goodbye, doubtful ones, a clip of ours. Shown, no bar
  wrong, right   taken, by hear-m2's marks
  drawn   let go, somebody faced it, and it had NOT just spoken: drawn by lot out of 376 such lines, unread. Without these the count sees only 37 of the 413 lines at which the lamp would be told the fact
Bars, before any call, in each of the two rounds:
  waits: at least three of the four taken · right: none lost · wrong and theirs together: at most two more taken than without it · drawn: at most two of 40 more
No verdict: more than two answers missing, or three of the four taken without the fact too, as there'd be nothing to win.
Our Qwen is asked; on the lamp it's the talk's model: a sign, no score."""
import json
import os
import sys
import urllib.error

from real_whom import ask

WAYS, ROUNDS = ("without", "told"), (1, 2)
GROUPS = ("waits", "right", "wrong", "theirs", "drawn", "aside")


def verdict(cases, got):
    """got: (line, way, round) -> word"""
    def taken(group, way, turn):
        return {c["n"] for c in cases if c["group"] in group and got.get((c["n"], way, turn)) == "lamp"}
    lines, ends = ["| | asked | taken without it, round 1 · 2 | with it, 1 · 2 |", "|---|---:|---:|---:|"], []
    for group in GROUPS:
        lines.append(f"| {group} | {sum(c['group'] == group for c in cases)} | " + " | ".join(" · ".join(str(len(taken((group,), way, turn))) for turn in ROUNDS) for way in WAYS) + " |")
    missing = len(cases) * 4 - len(got)
    for turn in ROUNDS:
        without, told = ({group: taken((group,), way, turn) for group in GROUPS} for way in WAYS)
        more = sum(len(told[g]) - len(without[g]) for g in ("wrong", "theirs"))
        bars = {"waits": len(told["waits"]) >= 3, "right": not without["right"] - told["right"], "not for it": more <= 2, "drawn": len(told["drawn"]) - len(without["drawn"]) <= 2}
        ends.append("NO VERDICT" if missing > 2 or len(without["waits"]) >= 3 else "HELD" if all(bars.values()) else "MISSED")
        lines.append(f"round {turn}: " + " · ".join(f"{name} {'held' if yes else 'missed'}" for name, yes in bars.items())
                     + "".join(f" · {g}, taken anew {sorted(told[g] - without[g]) or 'none'}, let go anew {sorted(without[g] - told[g]) or 'none'}" for g in GROUPS))
    turned = {way: sum(len({got.get((c["n"], way, t)) for t in ROUNDS}) > 1 for c in cases) for way in WAYS}
    end = "NO VERDICT" if "NO VERDICT" in ends else "HELD" if ends == ["HELD", "HELD"] else "MISSED"
    return [*lines, f"another word in the second round: {turned} · missing {missing}", f"rounds: {ends[0]}, {ends[1]} -> {end}"]


def test(cases):
    fact = "Somebody was facing you as it was said.\n"
    assert len({c["n"] for c in cases}) == len(cases) and all(c["group"] in GROUPS and c["off"] <= 15 for c in cases)
    same = [c["n"] for c in cases if c["without"] == c["told"]]
    assert all(c["told"].replace(fact, "", 1) == c["without"] for c in cases) and all(c["group"] == "waits" for c in cases if c["n"] in same)
    by = {g: [c["n"] for c in cases if c["group"] == g] for g in GROUPS}
    assert len(by["waits"]) == 4 and len(by["drawn"]) == 40

    def played(told=(), without=()):
        base = {*by["right"], *by["wrong"], *without}
        return {(c["n"], way, t): "lamp" if c["n"] in (base if way == "without" else base ^ set(told)) else "person" for c in cases for way in WAYS for t in ROUNDS}
    three = by["waits"][:3]
    for got, end in ((played(), "MISSED"), (played(three), "HELD"), (played(three[:2]), "MISSED"), (played([*three, by["right"][0]]), "MISSED"), (played([*three, *by["theirs"][:2]]), "HELD"),
                     (played([*three, *by["theirs"][:3]]), "MISSED"), (played([*three, *by["theirs"][:3], by["wrong"][0]]), "HELD"), (played([*three, *by["drawn"][:3]]), "MISSED"),
                     (played([*three, *by["aside"]]), "HELD"), (played(without=three), "NO VERDICT"), (dict(list(played(three).items())[3:]), "NO VERDICT")):
        assert verdict(cases, got)[-1].endswith(end), (end, verdict(cases, got))
    one = played(three)
    one[three[0], "told", 2] = "person"
    assert verdict(cases, one)[-1].endswith("HELD, MISSED -> MISSED")
    print("ok; lines", len(cases), {g: len(v) for g, v in by.items()}, "· calls", 4 * len(cases))


def main(argv):
    cases = json.load(open(argv[0]))
    if argv[1:] == ["--test"]:
        return test(cases)
    got, late, first, why = {}, 0, True, ""
    for turn in ROUNDS:
        for case in cases:
            for way in WAYS:
                if why:
                    break
                try:
                    got[case["n"], way, turn], late = ask(case, way, 60 if first else 20), 0
                except urllib.error.HTTPError as error:
                    why = f"refused: {error.code}"
                except (OSError, ValueError, KeyError, IndexError) as error:
                    late += 1
                    print("left out:", case["n"], way, turn, type(error).__name__, flush=True)
                    why = "two in a row" if late == 2 else ""
                first = False
    with os.fdopen(os.open(argv[1], os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600), "w") as out:
        json.dump([[*key, word] for key, word in got.items()], out)
    print(*([f"ended: {why}"] if why else []), *verdict(cases, got), sep="\n")
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
