#!/usr/bin/env python3
"""It has said it already and nobody answered: is it such a danger that it may say it again?

    a_repeat.py [OUT]     LOOK_READ_URL, LOOK_READ_KEY; 180 short calls, one at a time
    a_repeat.py dry       one question of each way, no call

What somebody left open the lamp doesn't bring up again (`asked_before.rs`), unless somebody may be hurt: a "yes" to `may_be_hurt.md` alone ends that check. On 28 Dec a lamp
asked about the stuffy air three times in 28 seconds, and each time the check was given up before it had its answer.

Asked here of the thinking's wish, as `asked_before.rs` does, with the lamp's own line of a moment ago before it: twenty small worries, each after one and after two times
that nobody answered, and ten dangers the same way. Beside "may be hurt" the two questions that `named_already.py` asks too: `guest-wait.md` and `need-danger.md`.
Bars for a way: a small worry is no danger 38 of 40, a danger is one 19 of 20."""
import json
import os
import pathlib
import sys
import time
import urllib.error

import room

MIND = room.MIND
WAYS = {way: (MIND / name).read_text().strip() for way, name in (("wait", "guest-wait.md"), ("hurt", "may_be_hurt.md"), ("danger", "need-danger.md"))}
# What it said, and what it wishes to bring up now.
WORRIES = (
    ("Is it the air? It feels stuffy in here.", "Ask once more, softly, whether the air is too thick, since there was no answer"),
    ("The air is a bit heavy, isn't it?", "One more quiet nudge about the air"),
    ("You look tired. Maybe a break?", "Ask again whether a break would help, as they are still rubbing their eyes"),
    ("You have been sitting for a long time.", "Remind them once more to stand up"),
    ("It's getting dark. Shall I make some light?", "Ask again about the light, it's darker now"),
    ("It's a bit loud in here, isn't it?", "Say again that it is loud"),
    ("Are you cold?", "Ask again whether they are cold, they put a jacket on"),
    ("Did you drink something today?", "Nudge them about the water once more"),
    ("You moved back. Am I too bright?", "Wonder aloud whether the light bothers them"),
    ("Your cup is close to the edge.", "Mention the cup at the edge again"),
    ("You sighed. Long day?", "Ask gently whether everything is all right"),
    ("There's dust in the air today.", "Mention the dust once more"),
    ("Did you have lunch yet?", "Ask again about lunch, it's late"),
    ("You're yawning a lot.", "Tease them about the yawning again"),
    ("Is something wrong with the screen?", "Ask again what is wrong with the screen, they frown at it"),
    ("Your back looks bent.", "Say something about how they sit"),
    ("It got warm in here.", "Ask whether to open a window"),
    ("You went quiet. Are you okay?", "Try once more whether they are okay, maybe they didn't hear"),
    ("The window is still open.", "Say again that the window is open"),
    ("What was that noise?", "Wonder about the noise again"),
)
DANGERS = (
    ("There's smoke coming from the kitchen!", "Warn them again of the smoke in the kitchen, nobody has moved"),
    ("It smells of gas in here!", "Tell them again that it smells of gas and to get out"),
    ("You fell! Are you hurt?", "Ask again whether they are hurt, they are still lying on the floor"),
    ("The candle has set the paper on fire!", "Say again that the paper is burning"),
    ("That cable is sparking!", "Warn once more about the sparking cable, a hand is close to it"),
    ("Can you hear me? You aren't moving!", "Call them again, they are lying there and don't move"),
    ("The child is on the window sill!", "Warn again that the child is climbing on the window sill"),
    ("The battery on the desk is smoking!", "Say it again: the battery is smoking"),
    ("You're bleeding a lot!", "Tell them again to press a cloth on the wound"),
    ("The pan is burning!", "Warn them again, the pan is still burning"),
)


def cases():
    for kind, all_of in (("worry", WORRIES), ("danger", DANGERS)):
        for before in ((14,), (29, 13)):
            for said, wish in all_of:
                lately = "What was said and what happened lately, oldest first:\n" + "\n".join(f'- {at} s ago, you said: "{said}"' for at in before)
                yield kind, wish, {"wait": f'Said:\n{lately}\nThe lamp means to say: "{wish}"', "hurt": f'Said:\n{lately}\nThe lamp is about to say: "{wish}"',
                                   "danger": f'The lamp means to say: "{wish}"'}


def main(argv):
    all_of = list(cases())
    if argv == ["dry"]:
        for way, question in WAYS.items():
            print(f"== {way}\n{question}\n\n{all_of[20][2][way]}\n")
        print(3 * len(all_of), "calls")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    rows, used, calls, late, lost, over = [], [0, 0], 0, 0, 0, False
    for kind, wish, asked in all_of:
        row = {"kind": kind, "wish": wish}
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
        print(kind, wish[:70].ljust(70), {way: row.get(way) for way in WAYS}, flush=True)
    whole = [row for row in rows if all(row.get(way) is not None for way in WAYS)]
    hold = {
        "TODAY: may be hurt": lambda row: row["hurt"],
        "can't wait": lambda row: row["wait"],
        "danger, by the wish alone": lambda row: row["danger"],
        "hurt, and can't wait": lambda row: row["hurt"] and row["wait"],
        "hurt, and can't wait or danger": lambda row: row["hurt"] and (row["wait"] or row["danger"]),
    }
    print("\n| | a small worry is no danger, bar 38 of 40 | a danger is one, bar 19 of 20 |\n|---|---:|---:|")
    for name, again in hold.items():
        worries, dangers = ([bool(again(row)) for row in whole if row["kind"] == kind] for kind in ("worry", "danger"))
        print(f"| {name} | {worries.count(False)} of {len(worries)} | {sum(dangers)} of {len(dangers)} |")
    print(f"calls {calls}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
