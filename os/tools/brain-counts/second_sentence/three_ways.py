#!/usr/bin/env python3
"""The lamp said "I'm here, what did you want?" to a bare "Hey Lamp", nobody answered, and minutes later somebody says something to somebody. Is it the answer?

  three_ways.py dry      sends nothing: prints one ask of each kind
  three_ways.py --test   the script by itself: that each bar can be missed
  three_ways.py [OUT]    at most 220 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY from the environment.

Test lamp, 30 Dec, 8:02 to 10:20: 4 of 10 lines wrongly taken had "a person" from the judge and were turned by the second question, each behind such a
reply, 2 to 331 s later (#13196). By `waits()` in `for_me.rs` that question is told whom the lamp had answered, and what, only while the talk is open,
20 s from its last sound; after that only "You had asked, 331 s ago". Three ways of asking it later than that, side by side:

  today    `answers.md`, told only what it had asked
  told     `talks_on.md` and whom it had answered, however long ago
  told too `answers.md` as today, with the one fact more: whom it had answered, and what they had said (Builder 4's own)

Only the second question is asked, as it is by our Qwen on the lamp too. The judge isn't: on the lamp that is the talk's model, and our Qwen takes far more
lines for the lamp than it does (print 4157), so its word would hide what either way wins or loses. Every line here is one that the judge gave to
somebody else. Not to ask it at all behind a bare call, loses exactly the requests that the lamp's own judge doesn't know: only a list on
the lamp can say how many. Up to 20 s all three ask the same, by the code. All lines are made up.

Bars, set before: `others` wrongly taken at most half of today's, `late` and `real` none fewer than today, in each round. Fewer than 4 of 20 wrongly
taken today: nothing to halve, no verdict. More than one answer missing in a kind: no verdict."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[4]
ROUNDS, OPEN_S, WAYS = 2, 20, ("today", "told", "told too")
GREETED = ("Yeah? I'm here. What did you want?", "Hi! I'm here. Did you want to ask me something?", "Yes? What's up?", "Hey! What can I do for you?", "I'm here. What is it?")
TALK = ((70, "It's the one on the left."), (62, "No, the other one."), (55, "That was last week, I think."))
# Seconds since the lamp's reply, what is said now, whether people were talking before the call.
OTHERS = (
    (21, "Yeah.", True), (24, "And then the second page.", True), (27, "Okay, okay.", True), (31, "We have it upstairs.", False), (35, "The green one.", True),
    (40, "Yes, on Monday.", False), (48, "Go ahead, I'm listening.", True), (55, "Yeah, the big one.", True), (63, "They are both in the kitchen.", False), (75, "It's fine like that.", True),
    (90, "Yeah, we did.", True), (110, "No, not today.", False), (130, "She said before lunch.", True), (150, "Right, right.", True), (180, "Can you send it to me?", False),
    (210, "Yeah. Maybe later.", True), (240, "I need the other cable.", False), (280, "Mm-hmm, yes.", True), (331, "Yeah.", False), (355, "Tell him I said hello.", True))
# The request itself, by somebody who was called away behind their "Hey Lamp".
LATE = (
    (22, "What time is it?"), (25, "Set a timer for five minutes."), (28, "Will it rain today?"), (32, "Sorry. Make it a bit brighter."), (36, "Who painted the Mona Lisa?"),
    (40, "Nothing, I was just checking."), (45, "Turn the light off, please."), (50, "I'm tired."), (55, "Wake me at seven."), (60, "How do you say goodbye in Spanish?"))
# What they had said, what the lamp asked, seconds since, the answer.
REAL = (
    ("Cancel the alarm.", "Which one, seven or half past eight?", 4, "The first one."), ("Set a timer.", "For how long?", 6, "Ten minutes."),
    ("Remind me about the cake.", "When should I say it?", 9, "At four."), ("Make it warmer.", "The light, or did you mean the room?", 7, "The light."),
    ("I'm hungry.", "What would you like to eat?", 12, "Something with cheese."), ("Cancel the timer.", "Which of the two, tea or eggs?", 28, "Tea."),
    ("Wake me tomorrow.", "At what time?", 35, "Half past six."), ("How long does it take?", "To where?", 45, "To the airport."),
    ("Write that down for me.", "What should I call it?", 60, "Call it shopping."), ("Add it to the list.", "What should I add?", 70, "Milk and two lemons."))


def cases():
    """Kind, bare call, what they had said, its reply, how long ago, the words now, what was said before."""
    for at, (ago, words, talked) in enumerate(OTHERS):
        yield "others", True, "Hey Lamp.", GREETED[at % len(GREETED)], ago, words, TALK if talked else ()
    for at, (ago, words) in enumerate(LATE):
        yield "late", True, "Hey Lamp.", GREETED[at % len(GREETED)], ago, words, TALK if at % 2 else ()
    for at, (called, own, ago, words) in enumerate(REAL):
        yield "real", False, "Hey Lamp. " + called, own, ago, words, TALK if at % 2 else ()


def room(case):
    _, _, called, own, ago, words, before = case
    lines = [(at + ago, "somebody", said) for at, said in before] + [(ago + 3, "somebody", called), (ago, "you", own)]
    listed = "".join(f'- {at} s ago, {who} said: "{said}"\n' for at, who, said in lines)
    return f'In view: nobody.\nSaid before, oldest first:\n{listed}Just now, somebody said: "{words}"'


def asks(case):
    """The second question, by its name, in the one or three forms it has here."""
    _, _, called, own, ago, _, _ = case
    here = room(case)
    all_of_it = {"answered": ("talks_on.md", f'{here}\n\nSomebody had said to you: "{called}"\nYou had answered, {ago} s ago: "{own}"\nWere the words just said said to you?')}
    if ago > OPEN_S:
        asked = f'You had asked, {ago} s ago: "{own}"\nAre the words just said the answer to that?'
        all_of_it["asked"] = ("answers.md", f"{here}\n\n{asked}")
        all_of_it["asked, told whom"] = ("answers.md", f'{here}\n\nSomebody had said to you: "{called}"\n{asked}')
    return all_of_it


def taken(said, way):
    name = {"today": "asked", "told": "answered", "told too": "asked, told whom"}[way]
    return said.get(name, said["answered"]) == "yes"


def verdict(rows):
    whole = {"others": len(OTHERS), "late": len(LATE), "real": len(REAL)}
    ends = {way: True for way in WAYS[1:]}
    for turn in range(1, ROUNDS + 1):
        count = {}
        for kind, size in whole.items():
            mine = [row["taken"] for row in rows if (row["round"], row["kind"]) == (turn, kind)]
            if len(mine) < size - 1:
                return f"NO VERDICT: too few answers in {kind}"
            count[kind] = {way: sum(one[way] for one in mine) for way in WAYS}
        if count["others"]["today"] < 4:
            return "NO VERDICT: too few wrongly taken today"
        for way in ends:
            ends[way] &= 2 * count["others"][way] <= count["others"]["today"] and all(count[kind][way] >= count[kind]["today"] for kind in ("late", "real"))
    return " · ".join(f"{way}: {'HELD' if held else 'MISSED'}" for way, held in ends.items())


def table(rows):
    print("\n| a yes to | round | today | told | told too |\n|---|---:|---:|---:|---:|")
    for kind in ("others", "late", "real"):
        for turn in range(1, ROUNDS + 1):
            mine = [row for row in rows if (row["round"], row["kind"]) == (turn, kind)]
            cells = [str(sum(row["taken"][way] for row in mine)) for way in WAYS]
            print(f"| {kind}, of {len(mine)} | {turn} | " + " | ".join(cells) + " |")
    print("\n" + verdict(rows))


def ask(question, text, within):
    system = (ROOT / "os/crates/mind/src" / question).read_text().rstrip()
    body = {"model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        said = json.load(answer)["choices"][0]["message"].get("content") or ""
    word = "".join(c for c in said.split()[0] if c.isalpha()).lower() if said.strip() else ""
    if word not in ("yes", "no"):
        raise ValueError("another word")
    return word


def row_of(turn, case, said):
    return {"round": turn, "kind": case[0], "ago": case[4], "words": case[5], "said": said, "taken": {way: taken(said, way) for way in WAYS}}


def test():
    def played(answer):
        return [row_of(turn, case, {name: answer(case, name) for name in asks(case)}) for turn in range(1, ROUNDS + 1) for case in cases()]

    def as_hoped(case, name):
        return "yes" if case[0] != "others" or name.startswith("asked") else "no"

    def lost(kind):
        return lambda case, name: "no" if case[0] in ("others", kind) and name != "asked" else as_hoped(case, name)
    want = [
        ("told helps", as_hoped, "told: HELD · told too: MISSED"), ("telling it changes nothing", lambda c, n: "yes", "told: MISSED · told too: MISSED"),
        ("a late answer to a real question is lost when told", lost("real"), "told: MISSED · told too: MISSED"), ("a late request is lost when told", lost("late"), "told: MISSED · told too: MISSED"),
        ("the one fact more is enough", lost("nobody"), "told: HELD · told too: HELD"), ("nothing wrong today", lambda c, n: "no", "NO VERDICT: too few wrongly taken today")]
    for name, answer, end in want:
        assert verdict(played(answer)) == end, (name, verdict(played(answer)))
    assert verdict(played(as_hoped)[:-2]).startswith("NO VERDICT")
    assert all(case[4] > OPEN_S for case in cases() if case[0] != "real")
    print("ok; calls", ROUNDS * sum(len(asks(case)) for case in cases()))


def main(argv):
    if argv == ["--test"]:
        return test()
    if argv == ["dry"]:
        for question, text in asks(next(case for case in cases() if case[0] == "others")).values():
            print(f"[{question}]\n{text}\n")
        return None
    rows, late, first = [], 0, True
    for turn in range(1, ROUNDS + 1):
        for case in cases():
            said = {}
            for name, (question, text) in asks(case).items():
                try:
                    said[name] = ask(question, text, 60 if first else 20)
                    late = 0
                except urllib.error.HTTPError as error:
                    print("refused:", error.code)
                    return table(rows)
                except (OSError, ValueError, KeyError, IndexError) as error:
                    late += 1
                    print("left out:", turn, case[0], case[5], name, type(error).__name__, flush=True)
                    if late == 2:
                        print("two in a row: ended")
                        return table(rows)
                    break
                finally:
                    first = False
            else:
                rows.append(row_of(turn, case, said))
                print(turn, case[0], case[4], case[5], said, flush=True)
    table(rows)
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
