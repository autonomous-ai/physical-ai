#!/usr/bin/env python3
"""A stop over the lamp's talk that is "more than a stop" by the short list, told once more as a line (contract 0.550): is it answered aloud?

    URL=… KEY=… MODEL=… python3 -B a_stop_as_a_line.py

"Stop the timer." has to get its answer. "Be quiet for a minute, lamp." has ended the talk already, and an answer aloud would be the lamp talking to
somebody who has just told it not to. Both go out as a line, and `pai-mind` asks whom each was said to. Two ways, over the same lines:

- **as it is:** as any line (`for_me_yours.md`, `own_words.md` beside it). Nothing says that a stop was heard, and "stop" is no answer it may give.
- **told of the sound:** the question a line with a stop's sound in it gets today (`for_me.md` and what `for_me.rs` tells of it). No word is new.

"lamp" is answered aloud, anything else isn't. The stops are those of this folder's counts that are more than a stop by the list; every line is invented.
**Bars, set before the run:** a stop is answered aloud at most 1 in 10; a request is still answered 18 of 20 or more.
Some 290 calls of one word, one after the other, two minutes. Two late in a row, or a refusal, end it. The lamp asks its talk's model the first way; this
is our Qwen, so it says which way is better and not how often it happens on the lamp."""
import collections
import json
import re
import time
import urllib.error

import blind
import blind_three
import blind_two
import differs
import stop_or_own as first
import stop_the_music
import told_to_stop

STOPS = {"stop", "enough", "quiet", "hush", "shush"}
PAUSES, PAIRS = {"wait", "pause"}, {("hold", "on"), ("hang", "on")}


def with_it():
    """The words that ask nothing more beside a stop, as `call/asked.rs` has them."""
    source = (first.MIND / "call/asked.rs").read_text()
    return set(re.findall(r'"([^"]+)"', source.split("const WITH_IT: &[&str] = &[", 1)[1].split("];", 1)[0]))


def only_stops(text, beside):
    """`stop_or_pause` of `call/asked.rs`."""
    if text.rstrip().endswith("?"):
        return False
    words, found, at = re.findall(r"[^\W_][\w']*", text.lower().replace("’", "'")), False, 0
    while at < len(words):
        pair = tuple(words[at:at + 2]) in PAIRS
        if words[at] in STOPS | PAUSES or pair:
            found, at = True, at + pair
        elif words[at] not in beside or found and words[at] in ("is", "that's"):
            return False
        at += 1
    return found


def as_any_line(saying, theirs):
    return (f"In view: one person.\nSaid before, oldest first:\n- 12 s ago, somebody said: \"Hey Lamp, tell me something about it.\"\n- just now, you said: \"{saying}\"\n"
            f"Just now, while you yourself were saying \"{saying}\", your microphone heard: \"{theirs}\"")


def main():
    beside = with_it()
    yours, whom, own = ((first.MIND / f"{name}.md").read_text() for name in ("for_me_yours", "for_me", "own_words"))
    moments = [("a stop", *moment) for moment in told_to_stop.SOMEBODY + blind.BLIND_SOMEBODY + blind_two.SOMEBODY_TWO + blind_three.SOMEBODY_THREE]
    moments += [("a request", *moment) for moment in stop_the_music.REQUESTS]
    lines = [(kind, saying, theirs) for kind, saying, heard in moments
             if (theirs := differs.remark(saying, heard)) and not only_stops(theirs, beside)]
    print(f"{sum(kind == 'a stop' for kind, *_ in lines)} of {sum(kind == 'a stop' for kind, *_ in moments)} stops go out as a line.\n", flush=True)
    rows, took, lates = [], [], 0
    for kind, saying, theirs in lines:
        heard = f"You were saying: \"{saying}\"\nYour microphone heard: \"{theirs}\"\nAre these your own words, come back?"
        asks = (("as it is", yours, as_any_line(saying, theirs)), ("own", own, heard), ("told of the sound", whom, first.told(saying, theirs, False)))
        said = {}
        for name, system, user in asks:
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
        if len(said) == 3:
            if said.pop("own") == "yes":
                said["as it is"] = "own"
            rows.append((kind, theirs, said))
    return tell(rows, took)


def tell(rows, took):
    print("| answered aloud | as it is | told of the sound | bar |\n|---|---:|---:|---|")
    for kind, bar in (("a stop", "at most 1 in 10"), ("a request", "18 of 20")):
        some = [said for of, _, said in rows if of == kind]
        told = " | ".join(f"{sum(said[way] == 'lamp' for said in some)} of {len(some)}" for way in ("as it is", "told of the sound"))
        print(f"| {kind} | {told} | {bar} |")
    for way in ("as it is", "told of the sound"):
        for kind in ("a stop", "a request"):
            some = [(theirs, said[way]) for of, theirs, said in rows if of == kind]
            print(f"\n{way}, {kind}: {dict(collections.Counter(word for _, word in some).most_common())}")
            wrong = [f"{theirs} ({word})" for theirs, word in some if (word == "lamp") == (kind == "a stop")]
            print(f"wrong: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
