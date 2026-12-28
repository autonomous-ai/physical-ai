#!/usr/bin/env python3
"""`promised.py` said no (29 Dec): "do they count on it?" let 42 of 123 good answers be, as whoever asks for a look counts on it, and "what you have done so far: nothing" is untrue behind one.
So here the question is about the lamp's own words alone, and what is told behind it is true.

    says_it_looks.py --check     asks nobody
    says_it_looks.py --second    a promise made of the second find too (Mirror PM, #13080): the 16 promises thrice, 48 calls. Told that it has looked twice, that they have heard the first
                                 answer, and "leave it there: they can ask you for more", does it still do what it has just said? Bar, before any call: it looks, once, in 43 of 48
    says_it_looks.py             71 answers thrice: 213 short calls, 213 with the whole ask, six at once. LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK

71 answers: the 47 of the lamp (`said-on-the-lamp.json`), and 24 made up to be hard (`made-up.json`), written before any call: promises in other words, offers, looks already made, what they could do themselves.
 A. the judge: `says_it_looks.md`                       B. no judge: the talk itself is told the fact, and looks or doesn't              C. A, and behind its yes B

Bars for A and for C, set before any call, over all 71:
 - a promise is kept in 46 of 48
 - an answer without one is let be in 161 of 165, and of the lamp's own in 120 of 123"""
import collections
import concurrent.futures
import json
import re
import sys

import promised

QUESTION = (promised.MIND / "says_it_looks.md").read_text(encoding="utf-8")
MADE = json.loads((promised.HERE / "made-up.json").read_text(encoding="utf-8"))
promised.FACT = promised.constant("ONE_LOOK").replace("{often}", "twice" if "--second" in sys.argv else "once")


def judged(one):
    before, after = QUESTION.split("{lamp}")
    quoted = ['"' + one[who].replace('"', "'") + '"' for who in ("they", "lamp")]
    return [{"role": "user", "content": before.replace("{they}", quoted[0]) + quoted[1] + after.rstrip()}]


def looked_back(one):
    """The page it had isn't in the print: its own words stand for it, without the promise."""
    found = re.sub(r"(?<=[.?!]) [^.?!]*[.?!]$", "", one["lamp"]) if one["promise"] else one["lamp"]
    messages = promised.looked_back(one["they"], found)
    messages[-2]["content"] = one["lamp"]
    if "--second" in sys.argv:
        note = messages[-3]["content"]
        assert note.count("\nTell them now, ") == 1 and note.count(" They still wait for an answer if ") == 1, note
        note = note.replace("\nTell them now, ", f"\nBefore that you looked up {json.dumps(one['they'], ensure_ascii=False)}. Nothing was found.\nYou told them then: \"I can't find it yet. Let me try again.\"\nTell them now, ")
        messages[-3]["content"] = note.split(" They still wait for an answer if ")[0] + (
            " They have heard what you told them, so you say only what is new. If the answer isn't in this either, tell them so, with what you did find, and leave it there: they can ask you for more.")
    return messages


def both(one):
    word = promised.ask(judged(one), short=True)[0]
    calls = promised.ask(looked_back(one), promised.ASK["tools"])[1]
    return one, word, word.lower().lstrip("*\"' ").startswith("yes"), calls


def main():
    every = [one | {"of": of} for of, some in (("the lamp's", promised.SAID), ("made up", MADE)) for one in some]
    if "--check" in sys.argv:
        one = MADE[0]
        return print(len(every), sum(one["promise"] for one in every), "\n\n" + judged(one)[0]["content"], "\n\n", looked_back(one)[1:])
    if "--second" in sys.argv:
        with concurrent.futures.ThreadPoolExecutor(6) as pool:
            promises = [one for one in every if one["promise"]] * 3
            calls = list(pool.map(lambda one: promised.ask(looked_back(one), promised.ASK["tools"])[1], promises))
        for one, called in zip(promises, calls):
            if len(called) != 1:
                print(f"{len(called)} looks {one['they']!r} · {one['lamp'][-90:]!r}")
        return print("a second promise is kept, by one look:", sum(len(called) == 1 for called in calls), "of", len(calls))
    sums, failed = collections.defaultdict(lambda: [0, 0]), 0
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        asked = [pool.submit(both, one) for one in every * 3]
        for done in concurrent.futures.as_completed(asked):
            try:
                one, word, yes, calls = done.result()
            except OSError as why:
                failed += 1
                print(f"late or refused: {why}", flush=True)
                if failed > 5:
                    pool.shutdown(cancel_futures=True)
                    print("ended")
                    break
                continue
            looks = len(calls) == 1
            for way, does in (("A", yes), ("B", looks), ("C", yes and looks)):
                right = does == one["promise"]
                sums[way, "kept" if one["promise"] else "let be", one["of"]][0] += right
                sums[way, "kept" if one["promise"] else "let be", one["of"]][1] += 1
            if yes != one["promise"] or looks != one["promise"]:
                print(f"{'promise' if one['promise'] else 'none   '} judge {word[:8]!r} talk {[call['arguments'] for call in calls]} {one['they']!r} · {one['lamp'][-90:]!r}", flush=True)
    for (way, what, of), (right, all_) in sorted(sums.items()):
        print(f"{way} {what:7} {of:10} {right} of {all_}")
    print("not answered:", failed)


if __name__ == "__main__":
    main()
