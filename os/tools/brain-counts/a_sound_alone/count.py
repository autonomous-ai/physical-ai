#!/usr/bin/env python3
"""The sound of its name was sure, and the words written down hold no name. Whose line was it? Since `530acff9f3` the judge says, told how sure the
sound was; before, the sound alone called. Is it any good at that? The question of `for_me_yours.md` to the word, with the room told as `for_me::told` does.

  count.py dry      sends nothing: prints one ask of each kind
  count.py [OUT]    96 short calls, one at a time. LOOK_READ_URL (the whole address of chat/completions) and LOOK_READ_KEY from the environment.
                    A call out of time is left out; two in a row, or a refusal, end the count.

Every line is made up. `call`: they called it and the name was lost or misread, and they want something of it. `not`: talk of people, a radio or a phone,
and scraps, in which something sounded like the name. The sound says 93 to 99 of 100 in both, so it can't be told by that.

Bars, written before any call, over three rounds: `not` 36 of 48 taken from it (by the sound alone it is 0), `call` 44 of 48 kept (by the sound alone 48).
Below 44 the way it was is better: a call that gets no answer is what somebody notices."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

MODEL = "qwen/qwen4-35b-a3b"
QUESTION = (pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/for_me_yours.md").read_text().rstrip()
ONE, TWO, NOBODY = "In view: one person.\n", "In view: two people.\n", "In view: nobody.\n"
FACING, AWAY = "The one who spoke was facing you before they spoke too.\n", "The one who spoke is turned away from you.\n"
LUNCH = ((9, "voice A", "Did you book the table for lunch?"), (5, "voice B", "Not yet, they don't pick up."))
PRINT = ((14, "voice A", "The printer is jammed again."), (8, "voice B", "I'll have a look in a minute."))
RADIO = ((11, "somebody", "And now the traffic on the northern ring road."), (4, "somebody", "Expect delays of up to twenty minutes."))
PHONE = ((12, "voice A", "Yes, I got your mail this morning."), (5, "voice A", "No, Thursday is better for me."))
LAMPS = ((20, "voice A", "Hey Lamp, what's the capital of Peru?"), (17, "you", "It's Lima."))
# Who is there, how the one who spoke stands, what was said before, whose words, the words, ms from the line's start to the sound, how sure.
CALL = (
    (ONE, FACING, (), "voice A", "What time is it?", -620, 97),
    (ONE, "", (), "voice A", "Set a timer for five minutes.", -540, 96),
    (ONE, FACING, (), "voice A", "Land, play some music.", 40, 95),
    (ONE, AWAY, (), "voice A", "Turn the light down a bit.", -700, 98),
    (TWO, FACING, LUNCH, "voice A", "What's the weather like at noon?", -480, 96),
    (TWO, "", PRINT, "voice B", "And, how do I clear a paper jam?", 60, 94),
    (NOBODY, "", (), "somebody", "Is anyone there?", -300, 99),
    (NOBODY, "", (), "somebody", "Remind me at four to call the bank.", -650, 97),
    (ONE, FACING, LAMPS, "voice A", "And of Chile?", -450, 95),
    (ONE, FACING, (), "voice A", "Can you hear me?", -520, 98),
    (TWO, FACING, PRINT, "voice A", "Tell us a joke.", -390, 96),
    (ONE, "", (), "voice A", "A lap, good morning.", 20, 93),
    (ONE, AWAY, (), "voice A", "Dance.", -560, 97),
    (TWO, "", LUNCH, "voice B", "Later, find me the number of that place.", 30, 94),
    (ONE, FACING, (), "voice A", "Look at this.", -610, 96),
    (ONE, "", LAMPS, "voice A", "Louder, please.", -430, 95),
)
NOT = (
    (TWO, "", LUNCH, "voice A", "Then try the other place.", 700, 96),
    (TWO, AWAY, LUNCH, "voice B", "Glad to.", 90, 95),
    (TWO, "", PRINT, "voice A", "It's the left tray.", 320, 94),
    (TWO, AWAY, PRINT, "voice B", "Yeah.", 0, 97),
    (NOBODY, "", RADIO, "somebody", "Back to you in the studio.", 850, 96),
    (NOBODY, "", RADIO, "somebody", "It landed late last night.", 210, 98),
    (ONE, AWAY, PHONE, "voice A", "Let me check and call you back.", 60, 95),
    (ONE, "", PHONE, "voice A", "Right.", 0, 93),
    (ONE, "", (), "voice A", "Hm.", 0, 94),
    (NOBODY, "", (), "somebody", "And.", 10, 97),
    (TWO, "", (), "somebody", "Plan.", 0, 96),
    (TWO, "", LUNCH, "voice B", "Anna, are you coming?", 260, 95),
    (NOBODY, "", (), "somebody", "The.", 0, 99),
    (TWO, AWAY, PRINT, "voice A", "Somebody left the lid open.", 640, 96),
    (ONE, AWAY, (), "somebody", "Thank you.", 120, 94),
    (TWO, "", LUNCH, "voice A", "Lunch.", 0, 96),
)


def told(case):
    view, stands, before, who, words, at, score = case
    lines = "".join(f'- {ago} s ago, {by} said: "{said}"\n' for ago, by, said in before) or "- nothing\n"
    when = "before" if at < 0 else "after"
    return (f"{view}{stands}Said before, oldest first:\n{lines}{abs(at)} ms {when} the start of this line you heard something much like your name: {score} of 100, "
            "and from 90 you are sure. A name there may be yours, written down wrong: that happens often. Or it was somebody's name that sounds like yours.\n"
            f'Just now, {who} said: "{words}"')


def ask(url, key, text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(url, json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + key})
    with urllib.request.urlopen(request, timeout=within) as answer:
        got = json.load(answer)
    use = got.get("usage") or {}
    return got["choices"][0]["message"].get("content") or "", use.get("prompt_tokens") or 0, use.get("completion_tokens") or 0


def main(argv):
    if argv == ["dry"]:
        print(QUESTION, told(CALL[4]), told(NOT[4]), sep="\n\n")
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    asks = [(kind, n, case) for _ in range(3) for kind, cases in (("call", CALL), ("not", NOT)) for n, case in enumerate(cases)]
    rows, used, late, lost = [], [0, 0], 0, 0
    for at, (kind, n, case) in enumerate(asks):
        try:
            said, into, out = ask(url, key, told(case), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", kind, n, type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        late, used[0], used[1] = 0, used[0] + into, used[1] + out
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"kind": kind, "n": n, "words": case[4], "said": said, "right": (word == "lamp") == (kind == "call")})
        print("ok " if rows[-1]["right"] else "BAD", kind.ljust(4), case[4].ljust(42), repr(said[:30]), flush=True)
    for kind, bar in (("call", 44), ("not", 36)):
        mine = [row["right"] for row in rows if row["kind"] == kind]
        print(f"{kind}: {sum(mine)} of {len(mine)} right (bar {bar} of 48)")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
