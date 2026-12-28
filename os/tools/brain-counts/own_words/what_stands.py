#!/usr/bin/env python3
"""Somebody spoke over the lamp's voice, it has fallen silent for that, and something they asked for earlier still stands: do they mean that?

    URL=… KEY=… MODEL=… python3 -B what_stands.py

"Stop the timer." over a story: `left_over.md` finds a further wish, and leaves such a line out (3 of 20, what_is_left.py). Asked what is to stop, the model said
"something else" of half of those who only want quiet (what_is_to_stop.py): it wasn't told what else there is. Here it is told: of each timer, reminder and job
that stands, by itself, whether they mean that one (`stops_that.md`, as `still_on.md` asks after a forget). Where nothing stands nothing is asked.
"more" to the first or "yes" to the second is a wish; whom it was said to is then asked as of any line with a stop's sound in it.
`blind_six.py` was written by somebody who had seen no question and no line, after the question stood. **Bars, set before the run:** who means that one is answered
aloud 36 of 40 or more; who only wants quiet at most 2 of 40; who means another thing is taken for that one at most 2 of 40.
360 calls of one word, one after the other, two minutes. Two late in a row, or a refusal, end it. Every line is invented."""
import json
import time
import urllib.error

import blind_six as six
import stop_or_own as first
from what_is_to_stop import SAYING, a_stop_alone

KINDS = (("means that one", six.THAT_ONE), ("only quiet", six.ONLY_QUIET), ("means another thing", six.OTHER_THING))


def as_listed(thing):
    """As the program lists it: a job is `work "…"`."""
    return thing.replace("a job for them: ", "work ")


def main():
    whom, left, that = ((first.MIND / f"{name}.md").read_text() for name in ("for_me", "left_over", "stops_that"))
    rows, took, lates = [], [], 0
    for kind, pairs in KINDS:
        for thing, words in pairs:
            if a_stop_alone(words):
                rows.append((kind, thing, words, {"left": "nothing", "that": "no", "whom": "nobody"}))
                continue
            said = {}
            for name, system, user in (("left", left, f'They said: "{words}"\nIs anything left that they want of the lamp?'),
                                       ("that", None, that.rstrip().replace("{thing}", as_listed(thing)).replace("{words}", json.dumps(words, ensure_ascii=False))),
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
                rows.append((kind, thing, words, said))
    return tell(rows, took)


def wish(said):
    return said["left"] == "more" or said["that"] == "yes"


def tell(rows, took):
    print("| | answered aloud | told as a line | taken for that one | \"more\" |\n|---|---:|---:|---:|---:|")
    wrong = []
    for kind, _ in KINDS:
        some = [row for row in rows if row[0] == kind]
        aloud = [wish(said) and said["whom"] == "lamp" for *_, said in some]
        print(f"| {kind} | {sum(aloud)} of {len(some)} | {sum(wish(said) for *_, said in some)} | {sum(said['that'] == 'yes' for *_, said in some)} | "
              f"{sum(said['left'] == 'more' for *_, said in some)} |")
        wrong += [f"{words} [{thing}] ({kind}: left {said['left']}, that {said['that']}, whom {said['whom']})" for (_, thing, words, said), one in zip(some, aloud)
                  if (said["that"] == "yes" if kind == "means another thing" else one != (kind == "means that one"))]
    print(f"\nwrong: {' · '.join(wrong) or 'none'}")
    if took:
        took.sort()
        print(f"\nTook {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[len(took) * 9 // 10]:.2f} s, the longest {took[-1]:.1f} s.")
    print(f"Used: {first.USED['calls']} calls, {first.USED['in']} tokens in, {first.USED['out']} out.")


if __name__ == "__main__":
    main()
