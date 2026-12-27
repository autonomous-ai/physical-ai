#!/usr/bin/env python3
"""Ten minutes with two people at the lamp (os/docs/ten-minutes-with-two.md), on the hour's own screen: who speaks, whose mouth only moves, who looks where.

    two.py two.json                       # the screen: Enter goes on, A again, S skips
    two.py two.json --count REC.jsonl     # one line for each step, from the hour's file or `pai-bus record-all`

Whose a line was for the lamp is read from `world/state` alone: the face it gave the line to (`happened`, `face.n`), or that nobody in view
said it (`heard.unseen`). It prints numbers, never a word that was said."""

import collections
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import hour  # noqa: E402

hour.PAGE = os.path.join(hour.HERE, "..", "..", "docs", "ten-minutes-with-two.md")
hour.NOWS = {}
# Who says the lines of a step: you, your friend, or your friend from behind the lamp, whom it can't see.
SAYS = {1: "you", 2: "you", 3: "friend", 4: "you", 5: "nobody", 6: "nobody", 7: "you", 8: "you", 9: "you", 10: "you"}
# Whether the lamp is asked something in it.
ASKED = {7: True, 8: False, 9: True, 10: False}


def faces(step):
    """The numbers of the faces that were in view in a step."""
    return {(one.get("face") or {}).get("n") for _, body in step.on("world/state") for one in body.get("people") or []} - {None}


def beside(steps, you):
    """The number of whoever was the first to be seen in one look with you. A number that comes later may be either of you again."""
    for step in steps:
        for _, body in step.on("world/state"):
            seen = {(one.get("face") or {}).get("n") for one in body.get("people") or []} - {None}
            if seen & you and seen - you:
                return seen - you if len(seen - you) == 1 else set()
    return set()


def lines_heard(rows):
    """Each line that was over: when it was first heard, and its entry as it was told last, as who said it may come later."""
    first, last, asked = {}, {}, hour.first_heard(rows)
    for at, topic, body in rows:
        if topic == "world/state":
            for entry in (body.get("happened") or {}).get("entries") or []:
                if "heard" in entry:
                    first.setdefault(entry["n"], asked.get(entry.get("ref"), at))
                    last[entry["n"]] = entry
    return [(first[n], last[n]) for n in sorted(first)]


def count(rows, log):
    of = {n: hour.Step(rows, *window) for n, window in hour.windows(log).items()}
    heard, out = lines_heard(rows), []
    # Alone in the picture in step 1 is you; whoever is seen beside you first is your friend.
    you = faces(of[1]) if 1 in of else set()
    friend = beside([of[n] for n in (2, 3, 4) if n in of], you)
    said_by = {step["n"]: len(hour.lines(step["say"])) for step in hour.steps()}

    def whose(entry):
        n = (entry.get("face") or {}).get("n")
        if n is not None:
            return "you" if n in you else "friend" if n in friend else "a new face"
        return "nobody" if entry["heard"].get("unseen") else "not known"

    for n, right in SAYS.items():
        if n not in of:
            continue
        step = of[n]
        if not step.rows:
            out.append((n, "WRONG", "nothing was recorded"))
            continue
        mine, said = [entry for at, entry in heard if step.begins <= at < step.ends], said_by[n]
        got = collections.Counter(whose(entry) for entry in mine)
        # A face lost and found again may have a new number: that is somebody to look up, unless nobody in view said the line.
        unsure = ("not known",) if right == "nobody" else ("not known", "a new face")
        wrong = sum(many for who, many in got.items() if who not in (right, *unsure))
        told = [f"{len(mine)} lines heard of {said}", f"{got[right]} given to {right}", f"{got['not known']} not known", f"{wrong} to somebody else"]
        if got["a new face"]:
            told.append(f"{got['a new face']} to a new face")
        # With every line of the page heard as whose it was, one more is the room's or a word in between: somebody looks at it.
        more = len(mine) > said
        fits, sure = bool(you) and (not wrong or got[right] >= said), got[right] == said and not more
        if n in ASKED:
            looks = collections.Counter()
            for _, body in step.on("world/state"):
                for one in body.get("people") or []:
                    if (one.get("face") or {}).get("n") in you:
                        looks["to it" if one.get("facing") else "away" if one.get("turned") == "away" else "can't tell"] += 1
            told.append("saw you turned " + ", ".join(f"{how} {looks[how]}" for how in ("to it", "away", "can't tell")))
            # Two answers to one question are one question answered.
            to = {line for _, line in step.answered}
            yours = to & {entry.get("ref") for entry in mine if whose(entry) == right}
            maybe = to & {entry.get("ref") for entry in mine if whose(entry) in unsure}
            told.append(f"{len(yours)} of your questions answered of {said if ASKED[n] else 0}" + (f", {len(to - yours)} answers to lines not known as yours" if to - yours else ""))
            if ASKED[n]:
                # Both known as yours, or too few answers for both however the rest is read: one was left open.
                fits = fits and (len(yours) >= said or got[right] < said <= len(yours | maybe))
                sure = sure and len(yours) >= said and not to - yours
            else:
                # With no line more than the page's, whatever was answered was one of them.
                fits, sure = fits and not yours and (more or not to), sure and not to
            # How it saw you is a result of its own, and somebody looks at it: a turn of the head is no mistake of the lamp's.
            most = looks.most_common(1)[0][0] if looks else None
            seen_right = most in (("to it", "can't tell") if n == 9 else ("away", "can't tell") if n == 10 else ("to it",) if ASKED[n] else ("away",))
            if not seen_right:
                told.append("NOT SEEN AS YOU SAT, look at this one")
        else:
            seen_right = True
            told.append(f"{len(step.lines(True)) + len(step.lines(False))} words of the lamp's in between")
        out.append((n, ("right" if sure and seen_right else "SHOW") if fits else "WRONG", ", ".join(told)))
    if 11 in of:
        others = set().union(*(faces(step) for step in of.values())) - you - friend
        out.append((11, "SHOW", f"{of[11].people()} people at most, {len(you)} faces were you, {len(friend)} your friend, {len(others)} came later" + ("" if (len(you), len(friend), len(others)) == (1, 1, 0) else ": not one each, read whose by hand")))
    return out


hour.count, hour.eyes = count, dict

if __name__ == "__main__":
    hour.main()
