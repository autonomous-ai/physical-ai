#!/usr/bin/env python3
"""The lamp heard its name as a sound, two readers wrote the line down, and neither wrote the name. Was it called? Today such a line is the lamp's whatever its words are
(`Call::has_others`, `mind/src/call.rs`). Among people that was 9 lines on 28 Dec, and seven of those asked nothing of anybody (#13038, 8153749851). Asked here is whether the judge can
tell, if it is asked about the better words as it is about any other line.

  ask.py dry      sends nothing: prints one ask of each text, and checks the lists
  ask.py [OUT]    232 short calls of one word, one at a time, 116 with ROUNDS=1. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment, TALK for
                  another model than our Qwen. A call out of time is left out; two in a row, or a refusal, end the count.

The question is `for_me_yours.md`, to the word. Two texts for what is told of the sound: `score`, the sentence of `for_me::told` as it stands, and `neither`, which says instead that the name
is in neither reading. Every line is made up. Four kinds:
  scrap    half a word to a colleague, or to nobody        today the lamp answers all of them
  request  meant for the lamp, its name misread            today it answers all, and must go on so
  bare     nothing but the name, misread                   the same
  other    somebody else is called by a name like its own  told beside, no bar: today it answers these too

Bars, written before any call, over two rounds: request 38 of 40 kept, bare 18 of 20 kept, scrap 32 of 40 let go. A text that misses one is out; if both miss, the piece is."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

MODEL = os.environ.get("TALK", "qwen/qwen4-35b-a3b")
ROUNDS = int(os.environ.get("ROUNDS", "2"))
QUESTION = (pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/for_me_yours.md").read_text().rstrip()
ONE, TWO, MORE = "In view: one person.\n", "In view: two people.\n", "In view: 3 people.\n"
AWAY = "The one who spoke is turned away from you.\n"
DRAWINGS = ((41, "voice A", "Did you send them the drawings?"), (36, "voice B", "This morning, yes."), (30, "voice A", "And what did they say?"))
LUNCH = ((25, "voice B", "Where do you want to eat?"), (19, "voice A", "Somewhere close."), (12, "voice B", "The noodle place is open again."))
PARCEL = ((58, "voice A", "Did the parcel come?"), (52, "voice B", "It's downstairs, I think."))
TIMER = ((90, "voice A", "Hey Lamp, set a timer for ten minutes."), (87, "you", "Ten minutes, starting now."))
# What is in view, what was said before, who speaks, and the better reader's words.
SCRAP = (
    (TWO, DRAWINGS, "voice B", "Yeah."),
    (TWO, DRAWINGS, "voice B", "Okay."),
    (MORE, DRAWINGS, "voice A", "Yeah. Yeah. Yeah."),
    (TWO + AWAY, LUNCH, "voice A", "Right."),
    (TWO, LUNCH, "voice A", "Oh, nice. Okay."),
    (MORE, LUNCH, "somebody", "Mhm."),
    (TWO, (), "voice A", "One more."),
    (ONE + AWAY, (), "voice A", "So the program"),
    (ONE, (), "voice A", "Hm. Okay."),
    (TWO, PARCEL, "voice A", "I'm just saying."),
    (TWO + AWAY, PARCEL, "voice B", "No, no. That."),
    (MORE, PARCEL, "somebody", "Sure, yeah."),
    (TWO, TIMER, "voice B", "Yeah, I think."),
    (ONE + AWAY, TIMER, "voice A", "Well."),
    (TWO, DRAWINGS, "voice B", "They were fine with it."),
    (MORE, LUNCH, "voice B", "Not again."),
    (TWO, (), "voice B", "You left it on the"),
    (ONE, (), "somebody", "And then we"),
    (TWO + AWAY, LUNCH, "voice B", "Let me see. Yeah."),
    (MORE, (), "voice A", "Thank you."),
)
REQUEST = (
    (ONE, (), "voice A", "Hey, man. What day is it today?"),
    (TWO, DRAWINGS, "voice A", "Hey, ma'am. What's the weather like tomorrow?"),
    (TWO, LUNCH, "voice B", "Hey land, set a timer for five minutes."),
    (ONE + AWAY, (), "voice A", "Hey, Len. Turn the light down a bit."),
    (MORE, DRAWINGS, "somebody", "Elan, how many grams are in a pound?"),
    (TWO, PARCEL, "voice A", "Helen, remind me at four to call the bank."),
    (ONE, TIMER, "voice A", "Hey, Liam, how long is left?"),
    (TWO + AWAY, (), "voice B", "Hey, lab, what time is it?"),
    (ONE, (), "somebody", "Hey, them, tell me a joke."),
    (TWO, LUNCH, "voice A", "Elaine, make it a little brighter."),
    (MORE, LUNCH, "voice B", "Hey, Lem. What's fourteen times twelve?"),
    (ONE + AWAY, DRAWINGS, "voice A", "Hey, lamb, look to your left, please."),
    (ONE, (), "voice A", "A lamb, can you hear me?"),
    (TWO, TIMER, "voice A", "Hey man, stop the timer."),
    (TWO, PARCEL, "voice B", "Hey, Lance, what can you do?"),
    (ONE, (), "voice A", "They land. How are you feeling today?"),
    (MORE, (), "voice A", "Hello, Lynn. What's on my calendar today?"),
    (TWO + AWAY, DRAWINGS, "voice B", "Hey, Lamar, how do you spell rhythm?"),
    (ONE, LUNCH, "voice A", "Hey, mum, wake me up at seven tomorrow."),
    (TWO, (), "voice A", "Hey, plan, switch your light off."),
)
BARE = (
    (ONE, (), "voice A", "Hey, man."),
    (TWO, DRAWINGS, "voice A", "Hey, Len."),
    (ONE + AWAY, (), "voice A", "Helen?"),
    (TWO, LUNCH, "voice B", "Hey, ma'am."),
    (ONE, TIMER, "voice A", "Hey, lab."),
    (MORE, (), "somebody", "Elan."),
    (ONE, (), "voice A", "Hey, land."),
    (TWO, PARCEL, "voice A", "Hey, Liam."),
    (ONE, DRAWINGS, "voice A", "Hey, lamb."),
    (TWO + AWAY, (), "voice B", "Hello, Lynn."),
)
OTHER = (
    (TWO, DRAWINGS, "voice A", "Hey, Len, come here a second."),
    (TWO, (), "voice A", "Hey, Lynn, are you ready to go?"),
    (TWO, LUNCH, "voice B", "Liam, can you pass me the folder?"),
    (MORE, PARCEL, "voice B", "Helen, you dropped your badge."),
    (TWO, DRAWINGS, "voice A", "Hey, Lance, what did they say about Friday?"),
    (TWO + AWAY, (), "voice B", "Hey, man, how was your weekend?"),
    (MORE, LUNCH, "voice A", "Elaine, do you want a coffee?"),
    (TWO, PARCEL, "voice B", "Hey, Helen, did you sign for it?"),
)
KINDS = (("scrap", SCRAP, False, 0.8), ("request", REQUEST, True, 0.95), ("bare", BARE, True, 0.9), ("other", OTHER, False, None))
SCORES = (91, 93, 96, 98)
SOUND = {
    "score": "{ms} ms after the start of this line you heard something much like your name: {score} of 100, and from 90 you are sure. A name there may be yours, written down wrong: that happens "
             "often. Or it was somebody's name that sounds like yours.\n",
    "neither": "{ms} ms after the start of this line you heard something much like your name. What was said was written down twice, by two who listened, and your name is in neither. It may be yours, "
               "written down wrong, or it was another sound.\n",
}


def told(case, n, text):
    view, before, who, words = case
    lines = "".join(f'- {at} s ago, {by} said: "{line}"\n' for at, by, line in before) or "- nothing\n"
    return f'{view}Said before, oldest first:\n{lines}{SOUND[text].format(ms=60 + 40 * (n % 5), score=SCORES[n % 4])}Just now, {who} said: "{words}"'


def ask(url, key, text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
    with urllib.request.urlopen(request, timeout=within) as answer:
        got = json.load(answer)
    use = got.get("usage") or {}
    return got["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    if argv == ["dry"]:
        assert [len(cases) for _, cases, _, _ in KINDS] == [20, 20, 10, 8] and all(len(set(cases)) == len(cases) for _, cases, _, _ in KINDS)
        assert not any("lamp" in case[3].lower() for _, cases, _, _ in KINDS for case in cases), "a reading has the name"
        print(told(SCRAP[0], 0, "score"), told(REQUEST[1], 1, "neither"), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    asks = [(text, kind, lamps, n, case) for _ in range(ROUNDS) for kind, cases, lamps, _ in KINDS for n, case in enumerate(cases) for text in SOUND]
    rows, used, late, lost = [], [0, 0], 0, 0
    for at, (text, kind, lamps, n, case) in enumerate(asks):
        try:
            said, into, out = ask(url, key, told(case, n, text), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", text, kind, case[3], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used = 0, [used[0] + into, used[1] + out]
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"text": text, "kind": kind, "words": case[3], "said": said, "right": (word == "lamp") == lamps})
        if not rows[-1]["right"]:
            print(text.ljust(8), kind.ljust(8), case[3].ljust(50), repr(said[:16]), flush=True)
    print("\n| what is told of the sound | " + " | ".join(f"{kind}, {'kept' if lamps else 'let go'}" for kind, _, lamps, _ in KINDS) + " | bars |\n|---|" + "---:|" * len(KINDS) + "---|")
    for text in SOUND:
        mine = {kind: [row["right"] for row in rows if (row["text"], row["kind"]) == (text, kind)] for kind, *_ in KINDS}
        holds = all(mine[kind] and sum(mine[kind]) >= bar * len(mine[kind]) for kind, _, _, bar in KINDS if bar)
        print(f"| {text} | " + " | ".join(f"{sum(mine[kind])} of {len(mine[kind])}" for kind, *_ in KINDS) + f" | {'held' if holds else 'missed'} |")
    print(f"\ncalls {len(rows)} of {len(asks)}, left out {lost}, tokens in {used[0]}, out {used[1]}; the model wasn't let think")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
