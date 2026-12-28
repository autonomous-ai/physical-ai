#!/usr/bin/env python3
"""Somebody spoke over the lamp's voice and it has fallen silent for that: is anything left that they want of it?

    URL=… KEY=… MODEL=… python3 -B what_is_left.py

"Stop the timer." is told to the mind as a line of its own then (contract 0.550), by a short list of words that are a stop and no more. People say much more
than that list when they only want quiet: 70 of 136 stops of the counts before would go out as lines (Reviewer 4, 29 Dec). Two ways here:
- **as it is:** whom such a line was said to (`for_me.md`). "lamp" is answered aloud.
- **asked first:** `left_over.md`, by their words alone. Only "more" goes on to that question.
Only what the short list lets through is asked at all, as in the program. `blind_four.py` was written by somebody who had seen no question and no line.
**Bars, by the blind lines asked first, set before the run:** who only wants quiet is answered at most 2 of 40; who wants more is answered 36 of 40 or more.
Some 320 calls of one word, one after the other, two minutes. Two late in a row, or a refusal, end it. Every line is invented.

**It came to** (29 Dec, 02:22, blind, asked first): 0 of 40 and 35 of 40; of 20 plain "stop the timer" 3."""
import json
import re
import time
import urllib.error

import blind
import blind_four as four
import blind_three as three
import blind_two as two
import differs
import stop_or_own as first
import stop_the_music as music

SAYING = "and every evening the keeper climbed"


def listed(name):
    source = (first.MIND / "call/asked.rs").read_text()
    body = source[source.index(f"const {name}:"):].split("= &[", 1)[1].split("];", 1)[0]
    return re.findall(r'"([^"]+)"', "\n".join(line.split("//")[0] for line in body.splitlines()))


STOPS, PAUSES, WITH_IT, ASKS = (set(listed(name)) for name in ("STOPS", "PAUSES", "WITH_IT", "ASKS"))
PAIRS = {("hold", "on"), ("hang", "on")}


def a_stop_alone(text):
    """`asked::stop_or_pause`: the whole line only stops or only pauses."""
    if text.rstrip().endswith("?"):
        return False
    words, stops, at = [word for word in re.split(r"[^\w']+", text.replace("\u2019", "'").lower()) if word], False, 0
    while at < len(words):
        pair = tuple(words[at:at + 2]) in PAIRS
        if words[at] in STOPS or words[at] in PAUSES or pair:
            stops, at = True, at + pair
        elif words[at] not in WITH_IT or stops and words[at] in ASKS:
            return False
        at += 1
    return stops


KINDS = (("only quiet, blind", four.ONLY_QUIET), ("more, blind", four.MORE),
         ("only quiet, known", [differs.remark(*one) for one in blind.BLIND_SOMEBODY + two.SOMEBODY_TWO + three.SOMEBODY_THREE]),
         ("more, known", [heard for _, heard in music.REQUESTS]))


def told(words):
    """What `for_me.rs` tells of a line in which nothing sounded like a stop word."""
    return (f"In view: one person.\nSaid before, oldest first:\n- 12 s ago, somebody said: \"Hey Lamp, tell me something about it.\"\n- just now, you said: \"{SAYING}\"\n"
            f"You were speaking when this sound came.\nJust now, while you yourself were saying \"{SAYING}\", your microphone heard: \"{words}\"")


def main():
    whom, left = ((first.MIND / f"{name}.md").read_text() for name in ("for_me", "left_over"))
    rows, took, lates = [], [], 0
    for kind, lines in KINDS:
        for words in lines:
            if not words or a_stop_alone(words):
                rows.append((kind, words, {"left": "nothing", "whom": "nobody"}))
                continue
            said = {}
            for name, system, user in (("left", left, f'They said: "{words}"\nIs anything left that they want of the lamp?'), ("whom", whom, told(words))):
                began = time.monotonic()
                try:
                    said[name] = first.ask(system, user)
                except urllib.error.HTTPError as error:
                    print(f"**Ended: refused ({error.code}).**")
                    return tell(rows, took)
                except (OSError, ValueError, KeyError) as error:
                    lates += 1
                    print(json.dumps({"kind": kind, "left out": type(error).__name__}), flush=True)
                    if lates == 2:
                        print("**Ended: two in a row had no answer.**")
                        return tell(rows, took)
                    break
                lates = 0
                took.append(time.monotonic() - began)
            if len(said) == 2:
                rows.append((kind, words, said))
    return tell(rows, took)


def tell(rows, took):
    print("| answered aloud | as it is | asked first | past the short list | \"more\" |\n|---|---:|---:|---:|---:|")
    wrong = []
    for kind, _ in KINDS:
        some = [row for row in rows if row[0] == kind]
        is_, asked = ([said["whom"] == "lamp" and (as_is or said["left"] == "more") for *_, said in some] for as_is in (True, False))
        print(f"| {kind} | {sum(is_)} of {len(some)} | {sum(asked)} | {sum(said['whom'] != 'nobody' for *_, said in some)} | {sum(said['left'] == 'more' for *_, said in some)} |")
        wrong += [f"{words} ({kind.split(',')[0]}: left {said['left']}, whom {said['whom']})" for (_, words, said), one in zip(some, asked) if one != kind.startswith("more")]
    print(f"\nwrong, asked first: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
