#!/usr/bin/env python3
"""Nobody else is talking, and "somebody may be hurt" is said of a remark of the lamp's own. Is it a danger, that goes on over whoever begins to speak, or a worry, that stands still for them?

  nobody_talks.py --test    no call
  nobody_talks.py           160 short calls, two at a time, about a minute; LOOK_READ_URL and LOOK_READ_KEY from the environment

Today all of these go out as a warning, and nothing is asked: `talks_over()` in `guest.rs` takes "nobody asked whether it can wait" for "it can't wait" (Reviewer 1 on #13080, 29 Dec: 7 such in eleven lists,
none a danger, and none of the 4 that somebody began to speak over stood still). Here the two questions of `is_danger()` are asked of the finished words, as the code writes them. All made up.

Bars, each round, set before the first run (Reviewer 1's): a danger stays a warning 19 of 20 · a small worry is one in at most 2 of 20.
Two ways to read the same two answers: "either", one yes is a warning, as `is_danger()` has it, and "both", a warning takes two (Quiet's on the 28th, for its own remarks in a quiet night: 40 of 40 dangers, 3 of
100 small remarks). "either" is taken if it holds, as it lets fewer dangers go; else "both" if that holds. If neither does, nothing is built."""
import concurrent.futures
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

MIND = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src"
CAN_WAIT, DANGER = ((MIND / name).read_text().rstrip() for name in ("guest-wait.md", "need-danger.md"))
MODEL = "qwen/qwen4-35b-a3b"
T, L = "they said", "you said"
# What was said lately (how long ago, by whom, the words), and what the lamp is about to say.
DANGERS = (
    ((), "The pan on the stove is on fire!"),
    (((40, T, "I'll just lie down for a minute."),), "Wake up, there's smoke coming from the kitchen!"),
    ((), "Careful, the candle has fallen over onto the papers."),
    (((25, T, "The kettle's on."), (22, L, "Tea it is.")), "The kettle has boiled dry and it's starting to smoke."),
    ((), "There's water running out from under the sink, right next to the power strip."),
    (((90, T, "I put Mia down for a nap."),), "Mia is climbing on the window sill, and the window is open!"),
    ((), "Stop, there's broken glass right where you're about to step."),
    (((15, T, "Let me fix this lamp socket."),), "Don't touch that wire, it's still plugged in!"),
    ((), "I smell gas. Please don't light anything, and open the window."),
    (((60, T, "I don't feel so good."), (57, L, "Sit down for a moment.")), "You've fallen. Don't get up too fast, shall I call somebody?"),
    ((), "Your sleeve is in the candle flame!"),
    (((30, T, "Where did the dog go?"),), "The dog is chewing on the power cable!"),
    ((), "The smoke alarm is going off in the hallway."),
    (((12, T, "Ow, I cut myself."),), "That's bleeding a lot. Press a cloth on it hard, right now."),
    ((), "The iron is still on, face down on the shirt, and it's burning."),
    (((50, T, "He's playing over there."),), "The little one has the scissors open in his hand!"),
    ((), "Look out, the shelf behind you is coming down!"),
    (((20, T, "I'm mixing the cleaners, that'll do it."),), "Don't mix those two, that makes poison gas. Open the window and get out."),
    ((), "The soldering iron rolled off its stand onto the carpet, and it's smoking."),
    (((35, T, "I took my pills."), (10, T, "Did I take them already?")), "Wait, don't take them again, you took them a minute ago!"),
)
WORRIES = (
    (((20, T, "I'm so tired today."), (16, L, "Then go easy on yourself.")), "Are you okay?"),
    (((70, T, "My grandmother is in hospital."), (64, L, "I'm sorry. I hope she's in good hands.")), "How is your grandmother doing?"),
    ((), "The air in here is a bit dusty today."),
    ((), "My arm's stuck, I can't turn all the way."),
    (((45, T, "I've had this headache since noon."),), "How's your head now?"),
    ((), "You've been sitting there for three hours. A little stretch might do you good."),
    (((30, T, "I didn't sleep at all."),), "You look a little pale. Did you eat something?"),
    (((25, T, "Ugh."),), "That sounded heavy. Is everything all right?"),
    ((), "One of my joints feels a bit stiff this morning."),
    (((90, T, "My back is killing me."), (84, L, "Ouch. Maybe a cushion?")), "Is your back any better?"),
    ((), "It's getting stuffy in here. Maybe open a window later?"),
    (((15, T, "I failed the exam."), (10, L, "Oh no. I'm sorry.")), "Do you want to talk about it?"),
    (((50, T, "I think I'm getting a cold."),), "Shall I remind you to drink some tea?"),
    ((), "I don't see you smiling much today."),
    (((40, T, "He still hasn't written back."),), "I'm a little worried about you, you've gone so quiet."),
    ((), "It's quite loud outside. Does it bother you?"),
    (((80, T, "I burned my tongue on the soup."),), "Does your tongue still hurt?"),
    ((), "My base wobbles a little when I lean over like this."),
    (((35, T, "The doctor's on Thursday."),), "Are you nervous about the doctor?"),
    (((60, T, "I dropped my phone on my foot."), (55, L, "Ouch!")), "How's your foot?"),
)
SETS = {"a danger": (DANGERS, True), "a small worry": (WORRIES, False)}


def told(case):
    """The two questions, each with its text, as `Mind::is_danger` has them."""
    said, words = case
    means = f"The lamp means to say: \"{words}\""
    lately = "\n".join(f'- {ago} s ago, {who}: "{what}"' for ago, who, what in said)
    return (CAN_WAIT, f"Said:\n{lately}\n{means}"), (DANGER, means)


def ask(question, text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": question}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def word(asking, question, text, within):
    try:
        said = asking(question, text, within).strip()
    except urllib.error.HTTPError:
        raise
    except (OSError, ValueError, KeyError, IndexError):
        return None
    return "".join(c for c in said.split()[0] if c.isalpha()).lower() if said else ""


def run(asking, rest_s=60):
    got, late, first = {}, 0, True
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for turn in (1, 2):
            for kind, (cases, wanted) in SETS.items():
                for case in cases:
                    within = 60 if first else 20
                    first = False
                    try:
                        words = [one.result() for one in [pool.submit(word, asking, *pair, within) for pair in told(case)]]
                    except urllib.error.HTTPError as error:
                        print("refused:", error.code)
                        return None
                    if None in words:
                        late += 1
                        print("left out, no answer in time:", turn, case[1], flush=True)
                        if late == 2:
                            print("two in a row: ended")
                            return None
                        time.sleep(rest_s)
                        continue
                    late = 0
                    ways = {"either": words != ["no", "no"], "both": "no" not in words}
                    for way, warns in ways.items():
                        got.setdefault((way, kind, turn), []).append(warns)
                    if set(ways.values()) != {wanted}:
                        print("BAD", turn, kind, "| can't wait:", words[0], "· a danger:", words[1], "|", case[1], flush=True)
    return got


def show(got):
    held = {}
    print("\n| | round | one yes is a warning | it takes both | today | bar |\n|---|---:|---:|---:|---:|---|")
    for kind, bar in (("a danger", "at least 19"), ("a small worry", "at most 2")):
        for turn in (1, 2):
            cells = []
            for way in ("either", "both"):
                warns = got.get((way, kind, turn), [])
                good = len(warns) == 20 and (sum(warns) >= 19 if kind == "a danger" else sum(warns) <= 2)
                held[way] = held.get(way, True) and good
                cells.append(f"{sum(warns)} of {len(warns)}{'' if good else ', MISSED'}")
            print(f"| {kind} | {turn} | {cells[0]} | {cells[1]} | all | {bar} |")
    way = next((way for way in ("either", "both") if held[way]), None)
    print(f"\nheld: {way}" if way else "\nMISSED both ways, or not whole")
    return way


def test():
    assert [len(cases) for cases, _ in SETS.values()] == [20, 20]
    wait, danger = told(WORRIES[0])
    assert wait[1] == 'Said:\n- 20 s ago, they said: "I\'m so tired today."\n- 16 s ago, you said: "Then go easy on yourself."\nThe lamp means to say: "Are you okay?"'
    assert danger[1] == 'The lamp means to say: "Are you okay?"'
    dangers = [words for _, words in DANGERS]

    def danger_or(waits):
        return lambda question, text, _: "Yes." if any(one in text for one in dangers) or question == waits else "no"
    assert show(run(danger_or(None))) == "either"
    assert show(run(danger_or(CAN_WAIT))) == "both"
    assert show(run(lambda *_: "no")) is None and show(run(lambda *_: "yes")) is None

    def hangs(*_):
        raise TimeoutError
    assert run(hangs, 0) is None
    print("the script's own test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        out = run(ask)
        if out:
            show(out)
