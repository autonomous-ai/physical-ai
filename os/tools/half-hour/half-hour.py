#!/usr/bin/env python3
"""Half an hour with a person at the lamp (os/docs/half-hour.md): shows each step, keeps when it began, and counts afterwards.

    half-hour.py steps.json                        # one step at a time, Enter as it begins
    half-hour.py steps.json --count REC.jsonl      # one line for each row, from `pai-bus record-all`

The steps are the page's own table, so the two never differ. It prints numbers and kinds, never a word that was said.
The computer's clock and the lamp's must agree to a second: both take theirs from the net."""

import argparse
import base64
import json
import os
import re
import sys
import time

PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "docs", "half-hour.md")


def steps():
    out = []
    for line in open(PAGE, encoding="utf-8"):
        cells = [cell.strip().replace("**", "") for cell in line.strip().strip("|").split("|")]
        if len(cells) == 6 and cells[0].isdigit():
            minute, second = cells[1].split(":")
            out.append(dict(n=int(cells[0]), at_s=int(minute) * 60 + int(second), who=cells[2], do=cells[3], say=cells[4], row=cells[5]))
    return out


def show(path):
    if os.path.exists(path):
        sys.exit(f"{path} is there already: take another name, nothing is overwritten")
    plan, began = steps(), {}
    for step in plan:
        input(f"\n\n\n   STEP {step['n']} of {len(plan)}, at {step['at_s'] // 60}:{step['at_s'] % 60:02}   for: {step['who'].upper()}\n\n"
              f"   DO    {step['do']}\n\n   SAY   {step['say']}\n\n   Enter as it begins ")
        began[step["n"]] = time.time() * 1000
        keep(path, began)
    input("\n\n   That was all. Enter once the lamp is quiet ")
    began["end"] = time.time() * 1000
    keep(path, began)


def keep(path, began):
    with open(path + ".new", "w") as out:
        json.dump(began, out)
    os.replace(path + ".new", path)


TOPICS = {"world/state", "world/events", "voice/state", "voice/line", "call/verdict", "controls/touch", "controls/pet", "act/request", "act/progress",
          "body/posture"}


def read(path):
    rows = []
    with open(path, encoding="utf-8") as lines:
        for line in lines:
            try:
                entry = json.loads(line)
                head = entry["header"]
                if head["topic"] in TOPICS:
                    rows.append((head["at_unix_ms"], head["topic"], json.loads(base64.b64decode(entry["payload_b64"]) or b"null") or {}))
            except (ValueError, KeyError, TypeError):
                continue  # a notice, a topic without its words, or the last line cut
    return sorted(rows, key=lambda row: row[0])


class Step:
    def __init__(self, rows, begins, ends):
        self.rows, self.begins, self.ends = [row for row in rows if begins <= row[0] < ends], begins, ends

    def on(self, topic):
        return [(at, body) for at, kind, body in self.rows if kind == topic]

    def lines(self, answers):
        """The lamp's own lines: answers to somebody, or said by itself."""
        return [at for at, b in self.on("voice/line") if b.get("by") == "lamp" and bool(b.get("answers")) == answers]

    def stops(self):
        return [at for at, b in self.on("act/request") if (b.get("action") or {}).get("kind") == "stop"]

    def quiet_after(self, at):
        rest = [when for when, b in self.on("voice/state") if b.get("state") == "resting" and when >= at]
        return rest[0] - at if rest else None

    def moves(self, status):
        return [at for at, b in self.on("act/progress") if b.get("kind") == "move" and b.get("status") == status]

    def events(self, kind):
        return [at for at, b in self.on("world/events") if b.get("kind") == kind]

    def people(self):
        return max([len(b.get("people") or []) for _, b in self.on("world/state")] or [0])

    def seconds(self, at):
        return f"{(at - self.begins) / 1000:.1f} s"


def count(rows, began):
    ends = sorted(began.values())
    of = {int(n): Step(rows, at, min(end for end in ends + [at + 120_000] if end > at)) for n, at in began.items() if n != "end"}
    out = []

    def row(n, name, right, told):
        if n in of:
            out.append((n, name, "SHOW" if right is None else "right" if right else "WRONG", told if of[n].rows else "nothing was recorded"))
            if not of[n].rows:
                out[-1] = (n, name, "WRONG", out[-1][3])

    def said(n, answers):
        return of[n].lines(answers) if n in of else []

    if 1 in of:
        row(1, "nobody there: says nothing", not said(1, False) and not said(1, True), f"{len(said(1, False)) + len(said(1, True))} lines")
    if 2 in of:
        came, hello = of[2].events("arrived"), said(2, False) + said(3, False)
        row(2, "walking in: seen once, one hello at most", len(came) == 1 and len(hello) <= 1,
            f"arrived {len(came)} times, {len(hello)} lines of its own in steps 2 and 3")
    if 3 in of:
        turned = len(of[3].events("facing"))
        row(3, "turning to it: seen each time", turned == 3, f"{turned} of 3 seen")
    if 4 in of:
        left, came, hello = of[4].events("left"), of[4].events("arrived"), said(4, False)
        row(4, "coming back: gone and back, one hello at most", (len(left), len(came)) == (1, 1) and len(hello) <= 1,
            f"left {len(left)}, arrived {len(came)}, {len(hello)} lines of its own")
    for n, name, asked in ((5, "you call it: answered", 3), (6, "your name", None), (7, "it knows you", None), (9, "a stranger", None),
                           (10, "two people: who am I", None), (12, "can you feel my hand", 4), (19, "forget me", None)):
        if n in of:
            answers = len(said(n, True))
            row(n, name, answers >= asked if asked else None, f"{answers} answers" + (f" to {asked}" if asked else ", read what it said") +
                f", {len(said(n, False))} lines of its own, {of[n].people()} people at most")
    if 8 in of:
        both = said(8, False) + said(8, True)
        row(8, "among yourselves: keeps out of it", not both, f"{len(both)} lines")
    if 11 in of:
        kinds = [b.get("gesture") for _, b in of[11].on("controls/touch") if b.get("source") == "head"]
        hm = [1 for _, b in of[11].on("act/request") if (b.get("action") or {}).get("what") == "hm"]
        tapped, stroked = kinds.count("tap"), kinds.count("stroke")
        row(11, "you touch it: each is felt", tapped == 3 and stroked == 5 and len(hm) == 3 and not of[11].stops(),
            f"{tapped} taps of 3, {stroked} strokes and rests of 5, {len(hm)} 'hm' of 3, {len(of[11].stops())} stops of 0")
    for n, name in ((13, "a hand stops its words"), (16, "a word stops its move")):
        if n in of:
            stops = of[n].stops()
            took = [of[n].quiet_after(at) for at in stops]
            wanted = 5 if n == 13 else 2
            if n == 13:
                right = len(stops) == wanted and all(ms is not None and ms < 1000 for ms in took)
                told = ", ".join("talked on" if ms is None else f"{ms:.0f} ms" for ms in took)
            else:
                cut = of[n].moves("stopped")
                after = [min([at - stop for at in cut if at >= stop] or [None], key=lambda ms: ms or 0) for stop in stops]
                right, told = len(stops) == wanted and all(ms is not None and ms < 1000 for ms in after), ", ".join(
                    "moved on" if ms is None else f"{ms:.0f} ms" for ms in after)
            row(n, name, right, f"{len(stops)} stops of {wanted}: {told or '-'}")
    if 15 in of:
        row(15, "you call it, and it turns to you", None, f"{len(of[15].moves('done'))} moves done, see the film")
    if 17 in of:
        # An act and the drawing it plays each tell the same end. A dance dips the arm (`folding`) and doesn't sit down.
        ends = [b.get("why") for _, b in of[17].on("act/progress")
                if b.get("kind") == "move" and b.get("status") == "stopped" and b.get("what") != "move.drawn"]
        folds = [b.get("stand") for _, b in of[17].on("body/posture")].count("folded")
        row(17, "a hand in its way: stops, and doesn't sit down", ends.count("hand") >= 6 and not folds,
            f"{ends.count('hand')} of 6 ended by a hand, {len(ends) - ends.count('hand')} otherwise, {'it folded' if folds else 'it never folded'}")
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("steps")
    parser.add_argument("--count", metavar="REC.jsonl")
    args = parser.parse_args()
    if not args.count:
        return show(args.steps)
    began = json.load(open(args.steps))
    for n, name, how, told in count(read(args.count), began):
        print(f"ROW | step {n} | {name} | {how} | {told}")


if __name__ == "__main__":
    main()
