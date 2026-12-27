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


def lines_heard(rows):
    """Each line that was over: when it was first told, and its entry as it was told last, as who said it may come later."""
    first, last = {}, {}
    for at, topic, body in rows:
        if topic == "world/state":
            for entry in (body.get("happened") or {}).get("entries") or []:
                if "heard" in entry:
                    first.setdefault(entry["n"], at)
                    last[entry["n"]] = entry
    return [(first[n], last[n]) for n in sorted(first)]


def count(rows, log):
    of = {n: hour.Step(rows, *window) for n, window in hour.windows(log).items()}
    heard, out = lines_heard(rows), []
    # Alone in the picture in step 1 is you; whoever else is there while the two of you sit side by side is your friend.
    you = faces(of[1]) if 1 in of else set()
    friend = set().union(*(faces(of[n]) for n in (2, 3, 4) if n in of)) - you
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
        got = collections.Counter(whose(entry) for at, entry in heard if step.begins <= at < step.ends)
        # A face lost and found again may have a new number: that is somebody to look up, unless nobody in view said the line.
        unsure = ("not known",) if right == "nobody" else ("not known", "a new face")
        wrong = sum(many for who, many in got.items() if who not in (right, *unsure))
        told = [f"{sum(got.values())} lines heard of {said_by[n]}", f"{got[right]} given to {right}", f"{got['not known']} not known", f"{wrong} to somebody else"]
        if got["a new face"]:
            told.append(f"{got['a new face']} to a new face")
        fits = not wrong and bool(you)
        if n in ASKED:
            looks = collections.Counter()
            for _, body in step.on("world/state"):
                for one in body.get("people") or []:
                    if (one.get("face") or {}).get("n") in you:
                        looks["can't tell" if one.get("facing_unknown") else "to it" if one.get("facing") else "away"] += 1
            told.append("saw you turned " + ", ".join(f"{how} {looks[how]}" for how in ("to it", "away", "can't tell")))
            answers = len(step.lines(True))
            told.append(f"{answers} answers of {said_by[n] if ASKED[n] else 0}")
            fits = fits and bool(looks) and (answers >= said_by[n] if ASKED[n] else not answers)
        else:
            told.append(f"{len(step.lines(True)) + len(step.lines(False))} words of the lamp's in between")
        out.append((n, ("right" if got[right] == said_by[n] else "SHOW") if fits else "WRONG", ", ".join(told)))
    if 11 in of:
        out.append((11, "SHOW", f"{of[11].people()} people at most, {len(you)} faces were you, {len(friend)} your friend" + ("" if (len(you), len(friend)) == (1, 1) else ": more than one each, read whose by hand")))
    return out


hour.count, hour.eyes = count, dict

if __name__ == "__main__":
    hour.main()
