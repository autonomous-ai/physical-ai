#!/usr/bin/env python3
"""An hour with people at the lamp (os/docs/hour-with-people.md): shows each step, keeps when it began, and counts afterwards.

    hour.py steps.json [--from 11]                 # one step at a time, Enter as it begins (and on each "now")
    hour.py steps.json --count REC.jsonl           # one line for each step, from `pai-bus record-all`

The steps are the page's own table, so the two never differ. It prints numbers and kinds, never a word that was said.
The computer's clock and the lamp's must agree to a second: both take theirs from the net."""

import argparse
import base64
import json
import os
import re
import sys
import time

PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "docs", "hour-with-people.md")


# The steps in which the operator says "now", and how often.
NOWS = {12: 3}


def steps():
    out = []
    with open(PAGE, encoding="utf-8") as page:
        lines = page.read().splitlines()
    for line in lines:
        cells = [cell.strip().replace("**", "") for cell in line.strip().strip("|").split("|")]
        if len(cells) == 7 and cells[0].isdigit():
            minute, second = cells[1].split(":")
            out.append(dict(n=int(cells[0]), at_s=int(minute) * 60 + int(second), who=cells[2], do=cells[3], say=cells[4], right=cells[5],
                            row=cells[6]))
    return out


def show(path, first):
    if os.path.exists(path):
        sys.exit(f"{path} is there already: take another name, nothing is overwritten")
    plan, began = [step for step in steps() if step["n"] >= first], {}
    for step in plan:
        input(f"\n\n\n   STEP {step['n']}, at {step['at_s'] // 60}:{step['at_s'] % 60:02}   for: {step['who'].upper()}\n\n"
              f"   DO     {step['do']}\n\n   SAY    {step['say']}\n\n   RIGHT  {step['right']}\n\n   Enter as it begins ")
        began[step["n"]] = time.time() * 1000
        keep(path, began)
        for n in range(NOWS.get(step["n"], 0)):
            input(f"\n   Say \"now\" and press Enter with it ({n + 1} of {NOWS[step['n']]}) ")
            began[f"{step['n']}.{n + 1}"] = time.time() * 1000
            keep(path, began)
    input("\n\n   That was all. Enter once the lamp is quiet ")
    began["end"] = time.time() * 1000
    keep(path, began)


def keep(path, began):
    with open(path + ".new", "w") as out:
        json.dump(began, out)
    os.replace(path + ".new", path)


TOPICS = {"world/state", "world/events", "voice/state", "voice/line", "call/verdict", "controls/touch", "controls/pet", "act/request", "act/progress",
          "body/posture", "gate/senses", "gate/muted", "robot/outcome"}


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


def ms(times):
    return ", ".join("never" if at is None else f"{at:.0f} ms" for at in times) or "-"


def count(rows, began):
    nows = {name: at for name, at in began.items() if "." in name}
    began = {name: at for name, at in began.items() if "." not in name}
    ends = sorted(began.values())
    of = {int(n): Step(rows, at, min(end for end in ends + [at + 600_000] if end > at)) for n, at in began.items() if n != "end"}
    out = []

    def row(n, right, told):
        if n in of:
            how = "SHOW" if right is None else "right" if right else "WRONG"
            out.append((n, how, told) if of[n].rows else (n, "WRONG", "nothing was recorded"))

    def own(n):
        return of[n].lines(False)

    def answers(n, least, most=None):
        """So many answers, and that somebody must have heard whether they were right."""
        if n in of:
            many = len(of[n].lines(True))
            fits = many >= least and (most is None or many <= most)
            row(n, None if fits else False, f"{many} answers to {least}, {len(own(n))} lines of its own, {of[n].people()} people at most")

    def silent(n):
        if n in of:
            said = len(own(n)) + len(of[n].lines(True))
            row(n, said == 0, f"{said} lines of 0")

    def stopped(n, least):
        """Its words end within a second of each stop."""
        if n in of:
            stops = of[n].stops()
            took = [of[n].quiet_after(at) for at in stops]
            hm = [1 for _, b in of[n].on("act/request") if (b.get("action") or {}).get("what") == "hm"]
            row(n, len(stops) == least and not hm and all(at is not None and at < 1000 for at in took),
                f"{len(stops)} stops of {least}, silent after {ms(took)}, {len(hm)} 'hm' of 0")

    if 1 in of:
        came = of[1].events("arrived")
        row(1, len(came) == 1 and len(own(1)) <= 1, f"arrived {len(came)} times of 1, {len(own(1))} lines of its own, one at most")
    answers(2, 6)
    answers(3, 3)
    if 4 in of:
        kinds = [b.get("gesture") for _, b in of[4].on("controls/touch") if b.get("source") == "head"]
        hm = [1 for _, b in of[4].on("act/request") if (b.get("action") or {}).get("what") == "hm"]
        row(4, (kinds.count("tap"), kinds.count("stroke"), len(hm)) == (3, 2, 3) and not of[4].stops(),
            f"{kinds.count('tap')} taps of 3, {kinds.count('stroke')} strokes of 2, {len(hm)} 'hm' of 3")
    stopped(5, 3)
    stopped(6, 2)
    answers(7, 1)
    if 8 in of:
        left, came = of[8].events("left"), of[8].events("arrived")
        known = any(one.get("known") for _, b in of[8].on("world/state") for one in b.get("people") or [])
        row(8, (len(left), len(came)) == (1, 1) and known and len(own(8)) == 1,
            f"left {len(left)}, arrived {len(came)}, {'known' if known else 'not known'}, {len(own(8))} lines of its own of 1")
    answers(9, 1)
    if 10 in of and 3 in of:
        told = [at for n in range(3, 11) if n in of for at, b in of[n].on("robot/outcome") if str(b.get("ask", "")).startswith("due")]
        row(10, None, f"{len(told)} tellings of something due since step 3")
    if 11 in of:
        turned = len(of[11].events("facing"))
        row(11, turned == 3 and not own(11), f"{turned} of 3 seen, {len(own(11))} lines of its own of 0")
    if 12 in of:
        seen, looks = of[12].events("facing"), [at for name, at in nows.items() if name.startswith("12.")]
        hit = sum(any(0 <= at - look < 4000 for at in seen) for look in looks)
        false = sum(not any(0 <= at - look < 4000 for look in looks) for at in seen)
        row(12, hit == len(looks) == 3 and not false, f"{hit} looks of {len(looks)} seen, {false} seen that were none")
    silent(13)
    answers(14, 2, 2)
    answers(15, 3)
    if 16 in of:
        row(16, None, f"{len(of[16].lines(True))} answers, {len(own(16))} lines of its own at {', '.join(map(of[16].seconds, own(16))) or 'no time'}")
    answers(17, 1, 1)
    silent(18)
    answers(19, 10)
    if 20 in of:
        shut = [at for at, b in of[20].on("gate/senses") if b.get("why") == "slide"]
        early = [at for at in of[20].lines(True) if shut and shut[0] <= at <= shut[-1]]
        row(20, None if shut and not early and of[20].lines(True) else False,
            f"{'shut' if shut else 'never shut'}, {len(early)} answers while shut, {len(of[20].lines(True))} in all")
    if 21 in of:
        asleep = [at for at, b in of[21].on("gate/muted") if b.get("reason") == "sleep"]
        ears = [at for at, b in of[21].on("gate/senses") if b.get("why") == "touched"]
        quiet = [at for at, b in of[21].on("act/request") if (b.get("action") or {}).get("kind") == "act" and asleep and at > asleep[0]]
        row(21, None if asleep and ears else False, f"{'slept' if asleep else 'never slept'}, ears opened by a touch: "
            f"{'yes' if ears else 'no'}, {len(quiet)} acts after that, {len(of[21].lines(True))} answers")
    if 22 in of:
        breaths = [at for at, b in of[22].on("act/request") if (b.get("action") or {}).get("what") == "falling_asleep"]
        slept, was = 0, False
        for _, b in of[22].on("gate/muted"):
            now = b.get("reason") == "sleep"
            slept, was = slept + (now and not was), now
        row(22, len(breaths) == 4 and slept == 1 and not was, f"{len(breaths)} breaths of 4, slept {slept} times of 1, {'asleep' if was else 'awake'} at the end")
    answers(23, 2)
    answers(24, 6)
    if 25 in of:
        first = [at for at in of[25].lines(True)]
        row(25, None, f"the first answer {of[25].seconds(first[0]) if first else 'never'} after the step began; the rest from the journal and the film")
    if 28 in of:
        row(28, None, f"{len(of[28].lines(True))} answers to 6, {len(of[28].moves('done'))} moves done, see the film")
    if 29 in of:
        row(29, None, f"{len(of[29].lines(True))} answers to 4, {len(of[29].moves('done'))} moves done, see the film")
    if 30 in of:
        stops, cut = of[30].stops(), of[30].moves("stopped")
        took = [min((at - stop for at in cut if at >= stop), default=None) for stop in stops]
        row(30, len(stops) == 3 and all(at is not None and at < 1000 for at in took), f"{len(stops)} stops of 3, still after {ms(took)}")
    if 31 in of:
        # An act and the drawing it plays each tell the same end. A dance dips the arm (`folding`) and doesn't sit down.
        whys = [b.get("why") for _, b in of[31].on("act/progress")
                if b.get("kind") == "move" and b.get("status") == "stopped" and b.get("what") != "move.drawn"]
        folds = [b.get("stand") for _, b in of[31].on("body/posture")].count("folded")
        row(31, whys.count("hand") >= 6 and not folds, f"{whys.count('hand')} of 6 ended by a hand, {'it sat down' if folds else 'it never sat down'}")
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("steps")
    parser.add_argument("--count", metavar="REC.jsonl")
    parser.add_argument("--from", dest="first", type=int, default=1, metavar="N", help="begin at this step, for people who come later")
    args = parser.parse_args()
    if not args.count:
        return show(args.steps, args.first)
    began = json.load(open(args.steps))
    names = {step["n"]: step["row"] for step in steps()}
    for n, how, told in count(read(args.count), began):
        print(f"ROW | step {n} | {names[n]} | {how} | {told}")


if __name__ == "__main__":
    main()
