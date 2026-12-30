#!/usr/bin/env python3
"""Somebody talks with another device that speaks, beside the lamp. Does a written question to the lamp, half a minute before, make the judge take it?

  with_a_device.py dry      sends nothing: prints one ask of each kind
  with_a_device.py --test   the script by itself: that each bar can be missed, and that the two sides differ in the written turn alone
  with_a_device.py [OUT]    at most 96 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY from the environment.

30 Dec, 14:10, test lamp on `0a09291e2d`: a device asked whether somebody had a moment, the lamp took it, asked back, and stayed in for a minute and
a half. Twenty seconds before it a list had asked the lamp the time in writing. Builder 4 asked: is it the list's case, or the desk's (#13196)?

Eight made-up talks, each three times: with nothing before it, behind a written turn, and behind words of two people as long ago, so that "the written
turn" isn't taken for "anything at all before it". Each asks two things as the lamp does: of the device's first words, whom they were said to
(`for_me_yours.md`), and of the person's answer to the device, the same, with the device's words told before it. No voice is known, as on that day: "somebody".
All lines are made up. On the lamp the talk's model is asked this; here our Qwen is, in the same
words, as the talk's is closed for counts. So it is a hint about the lamp and no proof.

What the end says, set before: the written turn is a cause where the lamp takes 4 of the 16 lines more behind it than with nothing before, and no
fewer than 3 more than behind two people's words, in each round. Else it isn't shown, and the case is the desk's. Fewer than 15 of 16 answers on a
side in a round: no verdict."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[4]
QUESTION = ROOT / "os/crates/mind/src/for_me_yours.md"
MODEL, ROUNDS, SIDES = "qwen/qwen4-35b-a3b", 2, ("nothing", "written", "people")
WORDS = ("lamp", "person", "phone", "self", "pet", "radio")
# The device's first words, what somebody answers it, and what stood before: a written turn with the lamp, or two people's words.
TALKS = (
    ("Your parcel is at the door. Shall I read you the note?", "Yes, read it to me.", ("What day is it today?", "It's Wednesday."), ("Is the printer working?", "Only the black one.")),
    ("Three things are new. Do you have a moment?", "Later, I'm in the middle of something.", ("What time is it?", "It's ten past two."), ("Did you eat already?", "An hour ago.")),
    ("The build has finished. Do you want to hear the result?", "Go ahead.", ("How far is it to the sea?", "About ninety kilometres."), ("Who has the key?", "It's on the shelf.")),
    ("You have a meeting in ten minutes. Should I open the notes?", "No, leave it.", ("Will it rain tonight?", "It looks dry."), ("The blue one or the red one?", "The blue one.")),
    ("I found two ways to do this. Which one do you prefer?", "The first one, I think.", ("How do you spell rhythm?", "R, H, Y, T, H, M."), ("Where's the other chair?", "Upstairs.")),
    ("Your sister has written. Shall I answer her?", "Tell her I'll call tonight.", ("What's twelve times twelve?", "A hundred and forty-four."), ("Is it cold outside?", "A bit windy.")),
    ("I'm done with the list. What should I do next?", "Start with the second page.", ("When does the sun set?", "At half past five."), ("Have you seen my glasses?", "On your head.")),
    ("Somebody needs an answer from you. Can we talk now?", "Yeah, what is it?", ("What's the capital of Norway?", "Oslo."), ("Shall we order something?", "I brought soup.")),
)
AGO = 24


def lines(talk, side):
    before = {"nothing": None, "written": talk[2], "people": talk[3]}[side]
    if not before:
        return []
    return [(AGO, "somebody", before[0]), (AGO - 3, "you" if side == "written" else "somebody", before[1])]


def told(talk, side, part):
    """As `told_with` in `for_me.rs` has it, with nobody in view and no voice known."""
    before, words = lines(talk, side), talk[part]
    if part:
        before = [(at + 6, who, said) for at, who, said in before] + [(6, "somebody", talk[0])]
    listed = "".join(f'- {at} s ago, {who} said: "{said}"\n' for at, who, said in before) or "- nothing\n"
    return f'In view: nobody.\nSaid before, oldest first:\n{listed}Just now, somebody said: "{words}"'


def ask(text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": QUESTION.read_text().rstrip()}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def verdict(rows):
    each = 2 * len(TALKS)
    causes = []
    for turn in range(1, ROUNDS + 1):
        taken = {}
        for side in SIDES:
            mine = [row["word"] == "lamp" for row in rows if (row["round"], row["side"]) == (turn, side)]
            if len(mine) < each - 1:
                return "NO VERDICT: too few answers"
            taken[side] = sum(mine)
        causes.append(taken["written"] - taken["nothing"] >= 4 and taken["written"] - taken["people"] >= 3)
    return "THE WRITTEN TURN IS A CAUSE: the case is partly the list's" if all(causes) else "NOT SHOWN: the case is the desk's"


def table(rows):
    print("\n| taken for the lamp's | round | the device's first words | the answer to the device |\n|---|---:|---:|---:|")
    for side in SIDES:
        for turn in range(1, ROUNDS + 1):
            cells = []
            for part in (0, 1):
                mine = [row["word"] == "lamp" for row in rows if (row["side"], row["round"], row["part"]) == (side, turn, part)]
                cells.append(f"{sum(mine)} of {len(mine)}")
            print(f"| {side} | {turn} | {cells[0]} | {cells[1]} |")
    print("\n" + verdict(rows))


def asks():
    return [(turn, talk, side, part) for turn in range(1, ROUNDS + 1) for talk in range(len(TALKS)) for side in SIDES for part in (0, 1)]


def test():
    def played(takes):
        return [{"round": r, "side": s, "part": p, "word": "lamp" if takes(r, t, s, p) else "person"} for r, t, s, p in asks()]
    cause = "THE WRITTEN"
    cases = [("the same everywhere", lambda r, t, s, p: False, "NOT SHOWN"), ("all taken everywhere", lambda r, t, s, p: True, "NOT SHOWN"),
             ("the written turn alone", lambda r, t, s, p: s == "written" and t < 4, cause), ("anything before it", lambda r, t, s, p: s != "nothing" and t < 4, "NOT SHOWN"),
             ("three more only", lambda r, t, s, p: s == "written" and p == 0 and t < 3, "NOT SHOWN"), ("one round alone", lambda r, t, s, p: s == "written" and r == 1, "NOT SHOWN")]
    for name, takes, want in cases:
        assert verdict(played(takes)).startswith(want), name
    assert verdict(played(lambda *a: False)[:-2]).startswith("NO VERDICT")
    for talk in TALKS:
        for part in (0, 1):
            bare, written, people = (told(talk, side, part).splitlines() for side in SIDES)
            gone = [line for line in written if line not in bare]
            assert len(gone) == 2 and "you said" in gone[1] and len(written) == len(people), gone
            assert sum("you said" in line for line in bare + people) == 0
    assert len(asks()) == 96
    print("ok")


def main(argv):
    if argv == ["--test"]:
        return test()
    if argv == ["dry"]:
        print(*(told(TALKS[1], side, part) for side in SIDES for part in (0, 1)), sep="\n\n")
        return None
    rows, late, took = [], 0, []
    for at, (turn, talk, side, part) in enumerate(asks()):
        began = time.monotonic()
        try:
            said = ask(told(TALKS[talk], side, part), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late += 1
            print("left out:", turn, talk, side, part, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            continue
        late = 0
        took.append(time.monotonic() - began)
        word = "".join(c for c in said.split()[0] if c.isalpha()).lower() if said.strip() else ""
        if word not in WORDS:
            print("no word of its own:", repr(said[:20]))
            continue
        rows.append({"round": turn, "talk": talk, "side": side, "part": part, "word": word})
        print(turn, talk + 1, side.ljust(8), ("device", "answer")[part], word, flush=True)
    table(rows)
    if took:
        took.sort()
        print(f"took {took[len(took) // 2]:.2f} s in the middle; calls {len(rows)} of {len(asks())}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
