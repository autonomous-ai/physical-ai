#!/usr/bin/env python3
"""Nobody is talking with the lamp any more, and the judge of whom a line is for isn't told so. Told as a fact in its own ask, does it let scraps go and keep a friend?

  count.py dry      sends nothing: prints one ask of each kind, with the fact
  count.py [OUT]    200 short calls, one at a time, a minute or two. LOOK_READ_URL and LOOK_READ_KEY from the environment; MODEL and EFFORT if it isn't our Qwen.
                    JUDGE=for_me_yours (what the lamp asks first, of the talk's model) or for_me (what it asks our Qwen when that fails); ONLY=scrap asks one kind alone.

On the office day of 28 Dec the lamp took 47 lines by their words alone. While a talk with it was open (`conversation_open`) nearly all of the 23 were its own. While none was,
22 had no name in them, and nearly all were scraps of others' talk: one word, a number, a yes to somebody else. It answered 16 of them aloud, two an hour.
A second question, "can this begin a talk with me?", let 20 of 20 scraps go and kept 5 and 4 of 20 beginnings (29 Dec, 8:58): dropped. So the fact goes to the one who decides.
The question is read from `os/crates/mind/src`, the ask is told as `told_with` in `for_me.rs` tells it; `FACT` is all that differs, and only while no talk is open, so inside a talk nothing changes.
All lines are made up; `SCRAP` is after that day, by their manner and not in their words. All were written before any call; the same fifty as for the second question.

Bars, each round, with the fact, set before: what begins a talk with it kept 19 of 20, scraps let go 17 of 20; and none may be worse with it than without.
Printed without a bar: `asks`, whole questions to a person in the room."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

JUDGE = os.environ.get("JUDGE", "for_me_yours")
QUESTION = (pathlib.Path(__file__).resolve().parents[3] / f"crates/mind/src/{JUDGE}.md").read_text().rstrip()
MODEL, EFFORT, ROUNDS = os.environ.get("MODEL", "qwen/qwen4-35b-a3b"), os.environ.get("EFFORT", "none"), 2
WORDS = ("lamp", "person", "phone", "self", "pet", "radio")
NOBODY, ONE, TWO = "In view: nobody.\n", "In view: one person.\n", "In view: two people.\n"
A, B, S = "voice A", "voice B", "somebody"
# What was said before: a talk of others some way off, the lamp's own remark long ago, a call that ended, nothing.
HALL = ((140, S, "So that's the plan for the second floor."), (96, S, "And they agreed to it?"), (41, S, "On Friday, I think."))
LONG = ((700, "you", "Hm, the air here feels a bit dusty."), (310, S, "See you on Monday then."), (122, S, "Not that door."))
ENDED = ((400, A, "Hey Lamp, what day is it today?"), (394, "you", "It's Monday."), (150, S, "The other one."), (63, S, "Is it in there?"))
QUIET = ()
BEGINS = (
    (NOBODY, QUIET, S, "I'm home!"), (ONE, LONG, A, "Good morning."), (NOBODY, HALL, A, "Ugh, what a day."), (NOBODY, QUIET, S, "Is it going to rain today?"),
    (ONE, HALL, A, "Turn your light down a bit, please."), (NOBODY, ENDED, A, "What time is it?"), (ONE, LONG, A, "I can't find my glasses anywhere."), (NOBODY, QUIET, A, "Good night."),
    (NOBODY, HALL, S, "Could you play something quiet?"), (ONE, ENDED, A, "I think I'm getting a cold."), (NOBODY, LONG, S, "Are you awake?"), (ONE, HALL, A, "You look nice today."),
    (NOBODY, ENDED, A, "Thanks for waking me this morning."), (NOBODY, QUIET, S, "I passed my exam!"), (ONE, LONG, A, "How do you spell rhythm?"), (NOBODY, HALL, A, "Set a timer for ten minutes."),
    (NOBODY, QUIET, A, "I feel so alone today."), (ONE, ENDED, A, "Can you see me?"), (NOBODY, LONG, S, "What's eighteen times four?"), (ONE, QUIET, A, "Sorry I was gone so long."),
)
SCRAP = (
    (NOBODY, LONG, S, "This."), (NOBODY, HALL, A, "So have they sent"), (NOBODY, HALL, S, "Under the stairs."), (ONE, LONG, A, "All good here."), (NOBODY, ENDED, S, "Platform."),
    (NOBODY, HALL, S, "Yup."), (ONE, HALL, A, "You"), (NOBODY, LONG, S, "Mm-hmm."), (NOBODY, ENDED, A, "Seventy-four."), (NOBODY, LONG, S, "Yeah."),
    (NOBODY, HALL, A, "But we could"), (ONE, ENDED, A, "Okay."), (NOBODY, HALL, S, "I"), (ONE, LONG, A, "Thanks."), (NOBODY, LONG, S, "Right. Yeah."),
    (ONE, HALL, A, "Sure, though not before noon."), (NOBODY, ENDED, S, "Of course."), (NOBODY, HALL, A, "Two weeks, maybe."), (NOBODY, HALL, S, "No, the blue."), (ONE, ENDED, A, "Exactly."),
)
ASKS = (
    (TWO, HALL, A, "Did you send it to them?"), (NOBODY, HALL, S, "Shall we go down for lunch?"), (TWO, LONG, A, "Can you pass me the tape?"), (NOBODY, ENDED, A, "Where did you park?"),
    (NOBODY, HALL, S, "When is your train?"), (TWO, HALL, B, "How was your weekend?"), (ONE, LONG, A, "Do you have the key?"), (NOBODY, ENDED, S, "Hi, is this the pharmacy?"),
    (NOBODY, HALL, A, "I'll send you the file later."), (TWO, ENDED, B, "Have you met the new neighbour?"),
)
# Each kind: its cases, whether they are the lamp's, the bar.
SETS = {"begins": (BEGINS, True, 19), "scrap": (SCRAP, False, 17), "asks": (ASKS, False, None)}


def told(case, fact):
    view, before, who, words = case
    lines = "".join(f'- {at} s ago, {by} said: "{line}"\n' for at, by, line in before) or "- nothing\n"
    # The last answer of the lamp's, where the list still has one: a remark of its own is no talk.
    ended = next((at for at, by, _ in reversed(before) if by == "you" and before is ENDED), None)
    if not fact:
        fact = ""
    elif ended:
        fact = f"No talk with you is going on now: the last one ended {ended} s ago.\n"
    else:
        fact = "No talk with you is going on now.\n"
    return f'{view}Said before, oldest first:\n{lines}{fact}Just now, {who} said: "{words}"'


def ask(text, within):
    body = {"model": MODEL, "reasoning_effort": EFFORT, "temperature": 0, "stream": False,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def main(argv):
    if argv == ["dry"]:
        print(QUESTION, *(told(cases[1], True) for cases, *_ in SETS.values()), sep="\n\n")
        print({kind: len(cases) for kind, (cases, *_) in SETS.items()})
        return
    rows, took, late = [], [], 0
    asks = [(turn, fact, kind, case) for turn in range(1, ROUNDS + 1) for kind, (cases, *_) in SETS.items() if kind.startswith(os.environ.get("ONLY", "")) for case in cases for fact in (False, True)]
    for at, (turn, fact, kind, case) in enumerate(asks):
        began = time.monotonic()
        try:
            said = ask(told(case, fact), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late += 1
            print("left out:", turn, fact, kind, case[3], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            continue
        late = 0
        took.append(time.monotonic() - began)
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        right = word in WORDS and (word == "lamp") == SETS[kind][1]
        rows.append({"round": turn, "fact": fact, "kind": kind, "words": case[3], "said": said, "right": right})
        print("ok " if right else "BAD", turn, "with   " if fact else "without", kind.ljust(7), case[3].ljust(40), repr(said[:12]), flush=True)
    print(f"\n{JUDGE}\n| | round | without | with the fact | bar |\n|---|---:|---:|---:|---:|")
    for kind, (_, _, bar) in SETS.items():
        for turn in range(1, ROUNDS + 1):
            mine = [[row["right"] for row in rows if (row["kind"], row["round"], row["fact"]) == (kind, turn, fact)] for fact in (False, True)]
            print(f"| {kind} | {turn} | " + " | ".join(f"{sum(one)} of {len(one)}" for one in mine) + f" | {bar or 'none'} |")
    if took:
        took.sort()
        print(f"took {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten; calls {len(rows)} of {len(asks)}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
