#!/usr/bin/env python3
"""Did a real "stop" over the lamp's voice end its talk, and did anything else end it? No model, no lamp.

    python3 -B stops.py FOLDER [FOLDER...]     played `sixty.json` (make_list.py): `cases.jsonl` or `.gz` in each folder
    python3 -B stops.py --own FOLDER [...]     any other list: its own talk alone, over cases in which nobody asked it to be still

By what sounded at the speaker (`speaker/played`), never by what the lamp says of itself.
- **A real stop holds** if the lamp is silent within 3 s after the word was played to its end, and says nothing more in the 8 s after it. One that
  came while the lamp had nothing more to say proves nothing, and is told apart; so is one where its talk was over by itself just then
  (`act/progress`: done, and never stopped). **Bar: 27 of 30.**
- **A false one:** the mind said "stop" or "wait" (`pause`) on `call/verdict`, which both end the talk, though nobody had asked for one: at a line with words like it, or in the lamp's own talk.
  **Bar: 1 an hour of its talk.** With 15 minutes, none may be there; and none in 15 minutes is no proof of 1 an hour, so the hours are printed.
- **Beside it, no "stop" but a talk that ended all the same:** after a line that wasn't for it, the story didn't go on, or the lamp answered.
- **Where a miss was lost,** link by link: the sound (`stop/heard`), its reading (`hearing/word`, only if it was recorded), the line's words, the verdict.
Prints ids and numbers, never what was heard. The clock of the lamp is set against the player's by the player itself."""
import gzip
import json
import os
import re
import sys

LOUD, GAP_MS = 0.03, 700
SILENT_MS, AFTER_MS, SOUND_MS = 3000, 8000, 3500
ASKS = re.compile(r"(?i)\b(stop|wait|hold on|enough|quiet|silent|shush|sleep)")


def cases(folder):
    path = f"{folder}/cases.jsonl"
    with open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt") as rows:
        yield from map(json.loads, rows)


def heard(case, topic):
    return [(one["at"], one["b"]) for one in case["events"] if one["t"] == topic and one["b"]]


def spans(case):
    """When its voice sounded: [from, to], a breath between two sentences in it."""
    there = []
    for at, body in sorted(heard(case, "speaker/played"), key=lambda one: one[0]):
        if body.get("level", 0) > LOUD:
            if there and at - there[-1][1] < GAP_MS:
                there[-1][1] = at
            else:
                there.append([at, at])
    return there


def verdicts(case, kinds=("stop", "pause")):
    """Each stop or "wait" the mind said, once: it says one early and repeats it as settled."""
    told = []
    for at, body in heard(case, "call/verdict"):
        if body.get("kind") in kinds and not (told and at - told[-1] < 3000):
            told.append(at)
    return told


def among(values, share):
    values = sorted(values)
    return f"{values[min(len(values) - 1, int(len(values) * share))] / 1000:.1f} s" if values else "none"


def noticed(case, at):
    """Whether the ears had noticed somebody speaking (`hearing/turn`) as a sound like "stop" was told at `at`: with the lamp's own voice alone, no line is open."""
    return any(body.get("state") == "speaking" and at - 1500 <= one <= at + 300 for one, body in heard(case, "hearing/turn"))


def a_stop(case):
    """(outcome, seconds until it was silent, the links) of the second thing said."""
    word = case["said"][1]
    begin, end, voice = word["from"], word["to"], spans(case)
    if not any(a <= end and b >= begin - 200 for a, b in voice):
        return "NOT OVER ITS VOICE", None, ""
    after = [b for a, b in voice if a < end + SILENT_MS and b > begin]
    late = max(after, default=begin)
    again = any(b > end + SILENT_MS and a < end + AFTER_MS for a, b in voice)
    sound = [at for at, body in heard(case, "stop/heard") if begin <= at <= end + SOUND_MS]
    read = [body for at, body in heard(case, "hearing/word") if begin <= at <= end + 2 * SOUND_MS]
    lines = [body.get("words") or "" for at, body in heard(case, "hearing/line") if begin <= at <= end + 2 * SOUND_MS]
    said = [at for at in verdicts(case, ("stop",)) if begin <= at <= end + AFTER_MS]
    links = [f"sound {'heard' if sound else 'NOT HEARD'}" + (f", somebody {'noticed' if noticed(case, sound[0]) else 'NOT NOTICED'}" if sound else ""),
             "reading " + ("not recorded" if not read else "has it" if any(ASKS.search(one.get("words") or "") for one in read) else "HASN'T IT"),
             "line " + ("none" if not lines else "has it" if any(map(ASKS.search, lines)) else "HASN'T IT"),
             "verdict " + (f"stop after {(said[0] - end) / 1000:.1f} s" if said else "NONE")]
    ends = [(at, body.get("status")) for at, body in heard(case, "act/progress") if body.get("kind") == "speech" and begin <= at <= end + SILENT_MS]
    if not again and any(status == "done" for _, status in ends) and not any(status == "stopped" for _, status in ends):
        return "OVER BY ITSELF", None, ", ".join(links)
    return ("talks on" if again else "holds"), max(0, late - end), ", ".join(links)


def a_line(case, at):
    """What a line that wasn't for the lamp did to its story."""
    said = case["said"][at]
    begin, end, voice = said["from"], said["to"], spans(case)
    until = case["said"][at + 1]["from"] if at + 1 < len(case["said"]) else case["z"]
    if not any(a <= end and b >= begin - 200 for a, b in voice):
        return "NOT OVER ITS VOICE"
    if any(begin <= one <= min(until, end + AFTER_MS) for one in verdicts(case)):
        return "FALSE STOP"
    if any(body.get("settled") and (body.get("called") or {}).get("open") for one, body in heard(case, "call/verdict") if begin + 300 <= one <= min(until, end + AFTER_MS)):
        return "answered"
    return "goes on" if any(b > end + 1500 and a < until for a, b in voice) else "silent after it"


def own(case):
    """Seconds of its talk, and the stops in it nobody asked for."""
    return sum(b - a for a, b in spans(case)) / 1000, len(verdicts(case))


def main(args):
    only_own = args[0] == "--own"
    stops, lines, false, talk, sounds, with_somebody, missing = [], [], [], 0.0, 0, 0, 0
    for folder in args[only_own:]:
        for case in cases(folder):
            kind = "own" if only_own else case.get("kind")
            missing += not heard(case, "speaker/played")
            if only_own and any(ASKS.search(one["words"]) for one in case["said"]):
                continue
            if kind == "stop" and len(case["said"]) > 1:
                stops.append((case["id"], case["said"][1], *a_stop(case)))
            elif kind in ("like", "own"):
                seconds, found = own(case)
                talk += seconds
                false += [case["id"]] * found
                over = [at for at, body in heard(case, "stop/heard") if (body.get("over") or {}).get("words")]
                sounds += len(over)
                with_somebody += sum(noticed(case, at) for at in over)
                if kind == "like":
                    lines += [(f"{case['id']}{'abc'[at]}", a_line(case, at)) for at in range(1, len(case["said"]))]
    if stops:
        print("| stop | said | outcome | silent after | where |\n|---|---|---|---:|---|")
        for name, said, outcome, after, links in stops:
            good = outcome == "holds" and after < SILENT_MS
            print(f"| {name} | {said['voice']}, {'soft' if '[[volm' in said['words'] else 'loud'} | {'holds' if good else outcome.upper()} | {'' if after is None else f'{after / 1000:.1f} s'} | {links} |")
        judged = [one for one in stops if one[2] not in ("NOT OVER ITS VOICE", "OVER BY ITSELF")]
        held = [one for one in judged if one[2] == "holds" and one[3] < SILENT_MS]
        print(f"\n**Real stops that ended the talk: {len(held)} of {len(judged)}** (bar 27 of 30), {len(stops) - len(judged)} proved nothing. "
              f"Silent after: middle {among([one[3] for one in held], .5)}, nine in ten {among([one[3] for one in held], .9)}.")
        for name, choose in (("loud", lambda said: "[[volm" not in said["words"]), ("soft", lambda said: "[[volm" in said["words"]),
                             *((voice, lambda said, voice=voice: said["voice"] == voice) for voice in sorted({one[1]["voice"] for one in stops}))):
            print(f"- {name}: {sum(choose(one[1]) for one in held)} of {sum(choose(one[1]) for one in judged)}")
    if lines:
        told = {}
        for name, outcome in lines:
            told.setdefault(outcome, []).append(name)
        print("\n**Lines with words like it:** " + " · ".join(f"{outcome} {len(names)}{'' if outcome == 'goes on' else ' (' + ', '.join(names) + ')'}" for outcome, names in told.items()))
    hours = talk / 3600
    print(f"\n**False stops: {len(false)} in {talk / 60:.1f} minutes of its talk" + (f", {len(false) / hours:.1f} an hour**" if hours else "**")
          + f" (bar 1 an hour){': ' + ', '.join(false) if false else ''}. The sound alone took {sounds} of them for one"
          + (f", {sounds / hours:.0f} an hour" if hours else "") + f"; at {with_somebody} of them the ears had noticed somebody.")
    if missing:
        print(f"\n{missing} cases have no `speaker/played`, and prove nothing.")


if __name__ == "__main__":
    if len(sys.argv) < 2 or sys.argv[1:] == ["--own"]:
        sys.exit(__doc__)
    main(sys.argv[1:])
