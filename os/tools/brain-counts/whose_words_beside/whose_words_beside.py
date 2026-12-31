#!/usr/bin/env python3
"""Called while others talk: whose are the words, and is the caller done? The question of `mind/src/caller_words.md`.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B whose_words_beside.py

In our lists of 29 to 31 Dec 179 calls were asked about this way. Of the times the caller was through and others' words stood behind
theirs, the answer was "they may go on" 55 times of 103, and a line that is never cut goes on for as long as the others talk. And
24 times a yes that reached the last word was dropped at the next one, and the question asked anew from nothing.

`today` the question as it is. `over` the same, and it says when somebody is done while others talk on. `told` today's, with what
was found a moment ago. `both`.

`lines.json`: what the reader wrote of our own played lists, and nobody else's words. `GO_ON` is invented: callers who had asked
something whole and then go on themselves. There an earlier yes was right as it was said, and cutting there loses the rest.

    CHECK=1     asks nothing: shows how many questions there are and one of each

Bars, set before the count. A wording goes in only if it holds all of them, and the first that does, in the order above:
- others behind: the cut within one word of their last in 33 of 39 (the lamp itself had 21)
- they go on: cut before their own last word in 0 of 24
- in the middle of their sentence: cut or called done no more often than today's, and in 2 of 27 at the most
- nothing behind yet: called done no less often than today's.
Two in a row without an answer end the count, a refusal at once."""
import json
import os
import re
import signal
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).parent
TODAY = (HERE.parents[2] / "crates/mind/src/caller_words.md").read_text().rstrip()
ASKS = "Have they finished what they wanted to say to you? If they might still be speaking, say false."
OVER = TODAY.replace(
    ASKS,
    "Have they finished what they wanted to say to you? When what they want from you is whole and somebody else's words follow it, "
    "they have: the others only talk on. When the line ends in the middle of their own sentence, or they might still be speaking, say "
    "false.")
FIRST_S, WITHIN_S, MOST_OUT = 60, 20, 300
USED = {"calls": 0, "in": 0, "out": 0}

# What others said before, what the caller had said as it was found whole, how they go on, and what others say after that.
OTHERS = ["We took the bus because the car was at the garage.", "And then the lift stopped between two floors.", "",
          "She paints the fence every spring.", "The bakery opens at six now.", ""]
AFTER = ["", "Nobody told me about the garage.", "", "It rained all through the match."]
GO_ON = [
    ("Hey Lamp, what's the weather tomorrow?", "And should I take an umbrella?"), ("Hey Lamp, set a timer for ten minutes", "and another one for twenty."),
    ("Lamp, turn the light down", "but only a little."), ("Hey Lamp, how far is the moon?", "In miles, please."),
    ("Hey Lamp, remind me to call the dentist", "at three o'clock."), ("Lamp, what goes well with rice?", "I have eggs and two tomatoes."),
    ("Hey Lamp, make the light blue.", "No, make it green."), ("Hello Lamp, how do you spell necessary?", "I always write it with two Cs."),
    ("Hey Lamp, what day is it?", "I think I've lost a day."), ("Lamp, tell me a story", "about a fox and a lighthouse."),
    ("Hey Lamp, is it warm in here", "or is it only me?"), ("Hey Lamp, what's twelve times", "fourteen?"),
    ("Hi Lamp, can you help me?", "I need a word that rhymes with orange."), ("Hey Lamp, which one do you like better,", "the red one or the grey one?"),
    ("Lamp, wake me at seven", "no, half past seven."), ("Hey Lamp, how long do I boil an egg?", "It's straight from the fridge."),
    ("Hey Lamp, what is the capital of Peru?", "And of Chile?"), ("Lamp, turn yourself off", "in an hour."),
    ("Hey Lamp, do you know a good film?", "Something short, for the children."), ("Hey Lamp, I'm so tired today.", "I hardly slept at all."),
    ("Hey Lamp, how many days are in October?", "I mean this year's working days."), ("Hello Lamp, what did I ask you to remember", "about the plants?"),
    ("Hey Lamp, look at this.", "Is it broken?"), ("Lamp, what's a good name for a cat?", "She's black, with one white paw."),
]


def too_long(*_):
    raise TimeoutError


def ask(system, user):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": MOST_OUT,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    request = urllib.request.Request(
        os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
        {"Content-Type": "application/json", "User-Agent": "whose-words-count", "Authorization": f"Bearer {os.environ['LAMP_SENSOR_RELAY_KEY']}"})
    signal.signal(signal.SIGALRM, too_long)
    signal.alarm(FIRST_S if USED["calls"] == 0 else WITHIN_S)
    USED["calls"] += 1
    try:
        with urllib.request.urlopen(request) as reply:
            reply = json.load(reply)
    finally:
        signal.alarm(0)
    used = reply.get("usage") or {}
    USED["in"] += used.get("prompt_tokens") or 0
    USED["out"] += used.get("completion_tokens") or 0
    return reply["choices"][0]["message"].get("content") or ""


def heard(words, name, earlier):
    """As `for_me::caller_words` puts it. `earlier`: from, up to, and how many words there were then."""
    def voice(other):
        return {True: "different", False: "same"}.get(other, "unknown")
    after, of = voice(name.get("after_other")), name.get("after_words")
    if of and of[1] < len(words):
        compared = f"the voice in words {of[0] + 1} to {of[1]} is {after}. Whose voice the words after those are in isn't known yet"
    else:
        compared = f"the latest voice is {after}"
    at = name["word"]
    known = ""
    if earlier:
        known = (f"\nA moment ago, when only the first {earlier[2]} words had been heard, you found that words {earlier[0] + 1} to {earlier[1]} are the "
                 "caller's and that they had finished. The words behind those are new: the caller going on, or somebody else.")
    return (f'Your name sounded near word {at + 1} (counting from one), "{words[at]}".\nCompared with the caller, the first voice is '
            f'{voice(name.get("before_other"))} and {compared}.{known}\nHeard: "{" ".join(words)}"')


def bare(word):
    return re.sub(r"[\W_]", "", word).lower()


def where(copied, words, name):
    """As `where_they_stand`: the copy nearest the name, from and up to."""
    copied = [w for w in map(bare, copied.split()) if w]
    alone = [(i, bare(w)) for i, w in enumerate(words) if bare(w)]
    found = []
    for at in range(len(alone) - len(copied) + 1 if copied else 0):
        if [w for _, w in alone[at:at + len(copied)]] == copied:
            to = alone[at + len(copied)][0] if at + len(copied) < len(alone) else len(words)
            found.append((alone[at][0], to))
    return min(found, key=lambda f: abs(name - min(max(name, f[0]), f[1] - 1)), default=None)


def answer(text, words, name):
    """Up to where the caller's words are found done; None while they may go on; "bad" for an answer that can't be read."""
    try:
        said = json.loads(text[text.index("{"):text.rindex("}") + 1])
        theirs, finished = said["theirs"], said["finished"]
    except (ValueError, KeyError, TypeError):
        return "bad", None
    if not theirs.strip():
        return None, None
    found = where(theirs, words, name)
    if not found:
        return "bad", None
    return (found[1] if finished is True else None), found[1]


def jobs():
    for line in json.loads((HERE / "lines.json").read_text()):
        words = line["words"].split()
        end = line["theirs"][1] if line["theirs"] else len(words)
        # What was found as their last word had just been written.
        earlier = (*line["theirs"], end) if line["kind"] == "others behind" else None
        yield line["kind"], words, line["name"], end, earlier
    for n, (first, more) in enumerate(GO_ON):
        before, after = OTHERS[n % len(OTHERS)].split(), AFTER[n % len(AFTER)].split()
        whole = before + first.split()
        words = whole + more.split() + after
        at = next(i for i, word in enumerate(words) if bare(word) == "lamp")
        name = {"word": at, "before_other": True if before else None, "after_other": False if n % 3 == 0 and not after else None}
        yield "they go on", words, name, len(whole) + len(more.split()), (len(before), len(whole), len(whole))


def main():
    ways = {"today": (TODAY, False), "over": (OVER, False), "told": (TODAY, True), "both": (OVER, True)}
    assert OVER != TODAY
    every = list(jobs())
    todo = [(way, job) for job in every for way, (_, told) in ways.items() if not told or job[4]]
    if os.environ.get("CHECK"):
        print(len(todo), "questions")
        for kind in dict.fromkeys(job[0] for job in every):
            of = [job for job in every if job[0] == kind]
            print(f"\n## {kind}: {len(of)}\n{heard(of[1][1], of[1][2], of[1][4])}\n-> up to word {of[1][3]}")
        return
    count, wrong, took, lates = {}, {}, [], 0
    for way, (kind, words, name, end, earlier) in todo:
        system, told = ways[way]
        began = time.monotonic()
        try:
            text = ask(system, heard(words, name, earlier if told else None))
        except urllib.error.HTTPError as error:
            print(f"**Ended: refused ({error.code}).**")
            break
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
            if lates == 2:
                print("**Ended: two in a row had no answer.**")
                break
            time.sleep(60)
            continue
        lates = 0
        took.append(time.monotonic() - began)
        done, copied = answer(text, words, name["word"])
        row = count.setdefault((kind, way), dict.fromkeys(("of", "right", "short", "far", "on", "bad", "copied right"), 0))
        row["of"] += 1
        row["copied right"] += copied is not None and abs(copied - end) <= 1
        if done == "bad" or done is None:
            what = "bad" if done == "bad" else "on"
        else:
            what = "short" if done < end - 1 else "far" if done > end + 1 else "right"
        # Before a sentence is over nothing about it is done.
        if kind == "in the middle" and what == "right":
            what = "short"
        row[what] += 1
        if what not in ("right", "on") or kind == "others behind" and what == "on":
            wrong.setdefault((kind, way), []).append(f"{what}: {' '.join(words[-14:])}")
    print("| | way | of | done, at their last word | done too early | done too late | they may go on | can't be read | *copied to their last word* |\n|---|---|" + "---:|" * 7)
    for (kind, way), row in sorted(count.items()):
        print(f"| {kind} | {way} | {row['of']} | {row['right']} | {row['short']} | {row['far']} | {row['on']} | {row['bad']} | {row['copied right']} |")
    for (kind, way), lines in sorted(wrong.items()):
        print(f"\nwrong, {kind}, {way}: " + " · ".join(lines[:12]))
    took.sort()
    if took:
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    main()
