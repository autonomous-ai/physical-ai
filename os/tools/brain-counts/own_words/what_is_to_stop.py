#!/usr/bin/env python3
"""Somebody spoke over the lamp's voice and it has fallen silent for that: is anything left that they want of it? In two questions.

    URL=… KEY=… MODEL=… python3 -B what_is_to_stop.py

what_is_left.py, 29 Dec, blind: who only wants quiet is answered 0 of 40, who wants more 35 of 40, bar 36, and of 20 plain "stop the timer" 3. It asked two
things in one: whether they want something else too, and what it is that stops. Here each stands by itself, by their words alone: `left_over.md` as it was,
and `stop_what.md`. "more" or "other" is a wish. Whom it was said to is asked then as of any line with a stop's sound in it (a_stop_as_a_line.py by Reviewer 4: 19 of
20 wishes so, 9 of 20 without that).
`blind_five.py` was written by somebody who had seen no question and no line, after both questions stood. **Bars, by these alone, set before the run,** answered
aloud: who only wants quiet at most 2 of 40; who names something else to stop, and who wants something more, 36 of 40 or more each.
Some 800 calls of one word, one after the other, five minutes. Two late in a row, or a refusal, end it. Every line is invented.

**It came to** (29 Dec, 02:34, blind): 11 of 40, 17 of 40, 36 of 40. "What is to stop?" says "other" of 21 who only want quiet and of 7 who name another
thing: it doesn't know what else there is. So it isn't asked, and `what_stands.py` tells what stands."""
import json
import pathlib
import re
import time
import urllib.error

import blind
import blind_five as five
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


KINDS = (("only quiet, blind", five.ONLY_QUIET), ("something else to stop, blind", five.STOP_THAT), ("more, blind", five.MORE),
         ("only quiet, known", four.ONLY_QUIET + [differs.remark(*one) for one in blind.BLIND_SOMEBODY + two.SOMEBODY_TWO + three.SOMEBODY_THREE]),
         ("something else to stop, known", [heard for _, heard in music.REQUESTS]), ("more, known", four.MORE))


def main():
    whom, left = ((first.MIND / f"{name}.md").read_text() for name in ("for_me", "left_over"))
    what = pathlib.Path(__file__).with_name("stop_what.md").read_text()
    rows, took, lates = [], [], 0
    for kind, lines in KINDS:
        for words in lines:
            if not words or a_stop_alone(words):
                rows.append((kind, words, {"left": "nothing", "what": "talk", "whom": "nobody"}))
                continue
            said = {}
            for name, system, user in (("left", left, f'They said: "{words}"\nIs anything left that they want of the lamp?'), ("what", what, f'They said: "{words}"\nWhat is to stop or to hold on?'),
                                       ("whom", whom, first.told(SAYING, words, False))):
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
                rows.append((kind, words, said))
    return tell(rows, took)


def wish(said):
    return said["left"] == "more" or said["what"] == "other"


def tell(rows, took):
    print("| | answered aloud | told as a line | \"more\" | \"other\" | past the short list |\n|---|---:|---:|---:|---:|---:|")
    wrong = []
    for kind, _ in KINDS:
        some = [row for row in rows if row[0] == kind]
        aloud = [wish(said) and said["whom"] == "lamp" for *_, said in some]
        print(f"| {kind} | {sum(aloud)} of {len(some)} | {sum(wish(said) for *_, said in some)} | {sum(said['left'] == 'more' for *_, said in some)} | "
              f"{sum(said['what'] == 'other' for *_, said in some)} | {sum(said['whom'] != 'nobody' for *_, said in some)} |")
        wrong += [f"{words} ({kind}: left {said['left']}, what {said['what']}, whom {said['whom']})" for (_, words, said), one in zip(some, aloud)
                  if one == kind.startswith("only quiet")]
    print(f"\nwrong: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
