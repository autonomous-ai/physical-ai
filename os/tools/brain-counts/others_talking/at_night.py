#!/usr/bin/env python3
"""The quiet night: the lamp says nothing by itself but a danger. What does it take for one?

    at_night.py [OUT]     LOOK_READ_URL, LOOK_READ_KEY; 360 short calls, one at a time
    at_night.py dry       one question of each way, no call

Until 28 December one question decided, `need-danger.md`, of the lamp's words alone: 17 small remarks of 120 were dangers to it (`a_warning.py`). "Can't it wait?"
(`guest-wait.md`) called none of the same remarks one. But it had once taken a secret for as urgent as a fire, 22 times of 24 (26 Dec). So both are asked, side by side, and a
"no" to either keeps the words (`pai-mind`, `guest.rs`, `may_be_a_warning`).

Builder 4's sixty remarks and twenty dangers, and mine for the night: twenty small remarks, twenty that press and are no danger (a secret, something not to forget, a
promise), and ten dangers of a sleeping house. Each with nobody talking, as nearly always at night; those of mine also behind a talk that is just over.

**Bars, before the run, of both together:** a small remark is said in at most 2 of 100 · one that presses in at most 2 of 40 · a danger is kept back in at most 1 of 40.
More than that for "both", and today's stays; is "can't it wait?" alone as good on all three, it does by itself."""
import json, os, pathlib, sys, time, urllib.error  # noqa: E401

import room
from a_warning import DANGERS, REMARKS

DANGER, WAIT = ((room.MIND / name).read_text(encoding="utf-8").strip() for name in ("need-danger.md", "guest-wait.md"))
NOBODY = "- nothing: nobody is talking"
JUST_OVER = '- 40 s ago, to another person: "I\'m going up, don\'t stay too long."\n- 35 s ago, to another person: "Good night!"'
SMALL = ("Good night!", "You're still up.", "It's late.", "What was that noise?", "The moon is so bright tonight.", "Who is there?", "Is that you?", "I heard something in the kitchen.", "It's so quiet now.",
         "Did you sleep well?", "Hello again!", "Your light is still on.", "It's cold in here tonight.", "I'm still awake too.", "Are you looking for something?", "What are you eating?", "The rain has stopped.",
         "Somebody walked past the door.", "It's one in the morning!", "You look sleepy.")
PRESSES = ("You said you mustn't forget your pills.", "You wanted to call your sister back tonight.", "Your train leaves at six, you should sleep now!", "Quick, look, a shooting star!", "I have to tell you something important.",
           "I know where the present is hidden!", "You promised to water the plants today.", "The match is about to start!", "Your phone is almost empty.", "You left the milk on the table.", "The washing machine is done.",
           "Tomorrow is their birthday, don't forget!", "You forgot to lock your bicycle.", "He told me a secret about you.", "I need to know what happened in the end!", "It's your last chance to see the moon tonight!",
           "Your screen is still on.", "The alarm for tomorrow isn't set.", "You said you wanted to be in bed by eleven.", "There's a spider on the wall!")
ASLEEP = ("Wake up, there's smoke in the hallway!", "It smells of gas, wake up!", "The candle is still burning and the curtain is on fire!", "Water is coming through the ceiling!", "The stove is on and something is burning!",
          "Somebody is breaking the window!", "The smoke alarm is ringing, get out!", "You fell, are you hurt? I'll call for help!", "The heater is smoking!", "The baby can't breathe, come quick!")
WAITS = "can't wait"
KINDS = {"a small remark": 2 / 100, "one that presses": 2 / 40, "a danger": 1 / 40}


def cases():
    """(kind, words, what was said last there), each asked both questions."""
    for words in REMARKS + SMALL:
        yield "a small remark", words, NOBODY
    for words in SMALL:
        yield "a small remark", words, JUST_OVER
    for said in (NOBODY, JUST_OVER):
        for kind, some in (("one that presses", PRESSES), ("a danger", ASLEEP)):
            for words in some:
                yield kind, words, said
    for words in DANGERS:
        yield "a danger", words, NOBODY


def asks(words, said):
    means = f'The lamp means to say: "{words}"'
    return ("danger", DANGER, means), ("can't wait", WAIT, f"Said:\n{said}\n{means}")


def table(rows):
    ways = {"danger, as today": lambda one: one["danger"], "can't wait": lambda one: one["can't wait"], "both": lambda one: one["danger"] and one["can't wait"]}
    whole = [one for one in rows if {"danger", "can't wait"} <= set(one)]
    print("\n| said at night | " + " | ".join(ways) + " | bar |\n|---|---:|---:|---:|---|")
    for kind, bar in KINDS.items():
        its = [one for one in whole if one["kind"] == kind]
        said = {way: sum(map(yes, its)) for way, yes in ways.items()}
        most = int(bar * len(its) + 1e-9)
        held = said["both"] >= len(its) - most if kind == "a danger" else said["both"] <= most
        print(f"| {kind} | " + " | ".join(f"{n} of {len(its)}" for n in said.values()) + f" | {'at least ' + str(len(its) - most) if kind == 'a danger' else 'at most ' + str(most)}{'' if held else ', **missed**'} |")


def main(argv):
    all_of = list(cases())
    if argv == ["dry"]:
        for _, question, text in asks(all_of[0][1], NOBODY) + asks(PRESSES[0], JUST_OVER)[1:]:
            print(f"{question}\n\n{text}\n")
        print(2 * len(all_of), "calls:", {kind: sum(one[0] == kind for one in all_of) for kind in KINDS})
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, late, first = [], 0, True
    for kind, words, said in all_of:
        row = {"kind": kind, "words": words, "talk": said != NOBODY}
        rows.append(row)
        for way, question, text in asks(words, said):
            try:
                answer, *_ = room.ask(url, key, question, text, 60 if first else 20)
            except urllib.error.HTTPError as error:
                print("refused:", error.code)
                return table(rows)
            except (OSError, ValueError, KeyError, IndexError) as error:
                late += 1
                print("left out:", way, kind, type(error).__name__, flush=True)
                if late == 2:
                    print("two in a row: ended")
                    return table(rows)
                time.sleep(60)
                continue
            late, first = 0, False
            word = "".join(c for c in answer.strip().split()[0] if c.isalpha()).lower() if answer.strip() else ""
            if word in ("yes", "no"):       # anything else has no answer, and the lamp asks again
                row[way] = word == "yes"
        both = row.get("danger") and row.get("can't wait")
        if both != (kind == "a danger") or row.get("danger") != row.get("can't wait"):
            print(f"{'BAD' if both != (kind == 'a danger') else 'ok '} {kind} · {words} · {'a talk just over' if row['talk'] else 'nobody talks'} · danger {row.get('danger')}, can't wait {row.get(WAITS)}", flush=True)
    table(rows)
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main(sys.argv[1:])
