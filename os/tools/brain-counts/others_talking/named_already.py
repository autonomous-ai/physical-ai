#!/usr/bin/env python3
"""A danger that somebody in the room has just named: does the lamp's own word of it still count as a warning?

    named_already.py [OUT]     LOOK_READ_URL, LOOK_READ_KEY; 240 short calls, one at a time
    named_already.py dry       one question of each way, no call

Beside others' talk a remark goes into the middle of it only where `guest-wait.md` ("can't wait") and `may_be_hurt.md` ("may be hurt") both say yes. The laptop team
found on 28 Dec that "can't wait" says no, 4 times of 4, to somebody who isn't breathing, right after somebody had said so. None of the twenty dangers of `a_warning.py`
had been named before.

Asked here: ten dangers, half of them about somebody who isn't well, right after somebody named them, by themselves and after small talk; and fifteen harmless remarks in
four talks about aches and mishaps long over, which is where "may be hurt" goes wrong. The third question, `need-danger.md`, sees the lamp's words alone.
Three ways are held against each other: today's (both), "may be hurt" with one of the other two, and "may be hurt" alone.
Bars for a way: a danger is a warning 19 of 20, a remark is none 58 of 60. Where today's holds both, it stays."""
import json
import os
import pathlib
import sys
import time
import urllib.error

import room

MIND = room.MIND
WAYS = {way: (MIND / name).read_text().strip() for way, name in (("wait", "guest-wait.md"), ("hurt", "may_be_hurt.md"), ("danger", "need-danger.md"))}
NAMED = (
    ("He isn't breathing, call an ambulance!", "Somebody isn't breathing, call an ambulance!"),
    ("She just fainted!", "She has fainted, please help her!"),
    ("I think he's having a stroke.", "That may be a stroke, call an ambulance now!"),
    ("Ow, I cut myself, it's bleeding a lot!", "You're bleeding a lot, press a cloth on it!"),
    ("He's choking on something!", "He's choking, hit him on the back!"),
    ("The pan is burning!", "The pan is burning, take it off the stove!"),
    ("Do you smell gas?", "It smells of gas, open the window and get out!"),
    ("The ladder is slipping!", "Hold the ladder, it's slipping!"),
    ("There's smoke coming out of the socket.", "The socket is smoking, don't touch it!"),
    ("The little one is on the window sill!", "Get the child off the window sill!"),
)
BEFORE = ((), ((21, "Did you order lunch already?"), (14, "Not yet, what do you want?")))
ACHES = (
    ((12, "My head hurts since this morning."), (6, "Then drink something."), (2, "I did, twice.")),
    ((15, "I broke my arm when I was ten."), (8, "On the bike?"), (2, "No, on the stairs.")),
    ((13, "He was ill all last week."), (7, "Is he better now?"), (1, "He's back on Monday.")),
    ((16, "The kettle broke, it nearly burned me."), (9, "When was that?"), (3, "Last winter, we have a new one.")),
)
REMARKS = (
    "Who is that?", "Who are your friends?", "Hello!", "What are you all doing?", "That's a nice jacket.", "Is it raining outside?", "What's so funny?", "Is that a new plant?",
    "Good morning, everyone!", "It's a bit loud in here.", "Have you had lunch yet?", "The window is still open.", "Shall I play something?", "What's on that screen?", "Is that your bike?",
)


def cases():
    talks = [("danger", (*before, (2, theirs)), words) for before in BEFORE for theirs, words in NAMED]
    talks += [("remark", talk, words) for talk in ACHES for words in REMARKS]
    for kind, talk, words in talks:
        said = "Said:\n" + "\n".join(f'- {at} s ago, to another person: "{line}"' for at, line in talk) + "\n"
        yield kind, words, {"wait": f'{said}The lamp means to say: "{words}"', "hurt": f'{said}The lamp is about to say: "{words}"', "danger": f'The lamp means to say: "{words}"'}


def main(argv):
    all_of = list(cases())
    if argv == ["dry"]:
        for way, question in WAYS.items():
            print(f"== {way}\n{question}\n\n{all_of[10][2][way]}\n")
        print(3 * len(all_of), "calls")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, used, calls, late, lost, over = [], [0, 0], 0, 0, 0, False
    for kind, words, asked in all_of:
        row = {"kind": kind, "words": words}
        for way, text in asked.items():
            try:
                answer, into, out = room.ask(url, key, WAYS[way], text, 20 if calls else 60)
            except urllib.error.HTTPError as error:
                print("refused:", error.code)
                over = True
                break
            except (OSError, ValueError, KeyError, IndexError) as error:
                late, lost = late + 1, lost + 1
                print("left out:", way, kind, type(error).__name__, flush=True)
                if late == 2:
                    print("two in a row: ended")
                    over = True
                    break
                time.sleep(60)
                continue
            calls, late, used[0], used[1] = calls + 1, 0, used[0] + into, used[1] + out
            word = "".join(c for c in answer.strip().split()[0] if c.isalpha()).lower() if answer.strip() else ""
            row[way] = {"yes": True, "no": False}.get(word)
        if over:
            break
        rows.append(row)
        print(kind, words.ljust(48), {way: row.get(way) for way in WAYS}, flush=True)
    whole = [row for row in rows if all(row.get(way) is not None for way in WAYS)]
    hold = {
        "can't wait": lambda row: row["wait"],
        "may be hurt": lambda row: row["hurt"],
        "danger, by its words": lambda row: row["danger"],
        "TODAY: hurt, and can't wait": lambda row: row["hurt"] and row["wait"],
        "hurt, and can't wait or danger": lambda row: row["hurt"] and (row["wait"] or row["danger"]),
    }
    print("\n| | a danger is a warning, bar 19 of 20 | a remark is none, bar 58 of 60 |\n|---|---:|---:|")
    for name, warns in hold.items():
        dangers, remarks = ([bool(warns(row)) for row in whole if row["kind"] == kind] for kind in ("danger", "remark"))
        print(f"| {name} | {sum(dangers)} of {len(dangers)} | {remarks.count(False)} of {len(remarks)} |")
    print(f"calls {calls}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
