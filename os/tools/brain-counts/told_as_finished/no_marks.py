#!/usr/bin/env python3
"""The mark a reader puts behind the last word: does the judge at a pause go by it, and is it better off without?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B no_marks.py        360 calls, no thinking, one word each, one at a time, some three minutes
    … python3 -B no_marks.py --stop        280 calls: a full stop in the comma's place, over the 40 whole and 40 broken-off lines not asked above, and and_then.py's again
    python3 -B no_marks.py --test

On the lamp "And in Japanese," stood open for 5.4 and 3.3 s: a comma behind a finished question (#13080, 29 Dec). The question says that a full stop or a question mark
says nothing; of a comma, or of no mark, it says nothing. All is asked as on the third build, with how it sounded (and_its_sound.py), the same number for each way.
  80 whole lines (40 of whole_or_half.py's fresh ones, 40 of and_then.py): as written · with a comma in the last mark's place · with no mark behind the last word
  60 broken off (40 fresh, 20 of and_then.py): as the reader writes them, with a full stop · with no mark"""
import random, re, sys, time, urllib.error
import and_its_sound, and_then, whole_or_half as lines

bare = lambda words: re.sub(r"[\s.,;:!?…-]+$", "", words)
WAYS = {True: {"as written": lambda words: words, "a comma behind it": lambda words: bare(words) + ",", "no mark behind it": bare},
        False: {"as written": lambda words: words, "no mark behind it": bare}}


STOP = {over: {"a comma behind it": lambda words: bare(words) + ",", "a full stop in its place": lambda words: bare(words) + "."} for over in (True, False)}


def cases(stop=False):
    asked = (lines.WHOLE, lines.HALF) if stop else (lines.FRESH_WHOLE, lines.FRESH_HALF)
    some = [(over, words, lines.OTHERS if others else lines.WITH_IT, sound) for over, words, others, sound, _ in and_its_sound.cases() if words in asked[not over]]
    return some + [(over, words, before, sound) for over, words, before, sound, _ in and_then.cases()]


def main(stop):
    count, wrong, lates, calls = {}, {}, 0, 0
    for over, words, before, sound in cases(stop):
        for way, writes in (STOP if stop else WAYS)[over].items():
            try:
                said = and_its_sound.ask(writes(words), before, and_its_sound.FACT.format(sound), calls == 0)
            except urllib.error.HTTPError as error:
                return print(f"**Refused ({error.code}): no count.**")
            except (OSError, ValueError, KeyError) as error:
                lates += 1
                print(f"left out, {way}: {type(error).__name__}", flush=True)
                if lates == 2:
                    return print("**Two in a row had no answer: no count.**")
                time.sleep(20)
                continue
            lates, calls = 0, calls + 1
            row = count.setdefault((over, way), [0, 0])
            row[0], row[1] = row[0] + (said == "done"), row[1] + 1
            if (said == "done") != over:
                wrong.setdefault((over, way), []).append(f"{writes(words)} ({said}, {sound})")
    print('| | "done" |\n|---|---:|')
    for (over, way), (done, of) in count.items():
        print(f"| {'whole' if over else 'broken off'}, {way} | {done} of {of} |")
    for (over, way), some in wrong.items():
        print(f"\nwrong, {'whole' if over else 'broken off'}, {way}: {' · '.join(some)}")
    print(f"\n{calls} calls")


def test():
    some = cases()
    assert sum(one[0] for one in some) == 80 and sum(not one[0] for one in some) == 60, len(some)
    assert bare("And in Japanese?") == "And in Japanese" and bare("Three, two…") == "Three, two" and WAYS[True]["a comma behind it"]("Why?") == "Why,"
    assert sum(len(WAYS[one[0]]) for one in some) == 360
    more = cases(True)
    assert len(more) == 140 and not {one[1] for one in more} & set(lines.FRESH_WHOLE + lines.FRESH_HALF) and STOP[True]["a full stop in its place"]("And in Japanese?") == "And in Japanese."
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main(sys.argv[1:] == ["--stop"])
