#!/usr/bin/env python3
"""The judge said "in the middle", and it stays silent. Asked again, does it come off it sooner if it's told how they sounded?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B still_silent.py        320 calls, no thinking, one word each, one at a time, some three minutes
    python3 -B still_silent.py --test

On the lamp the long waits lie here and not in the first question: "And in Japanese," stood for 5.4 s through one "not yet" after the other (#13080, 29 Dec). The question of a
longer pause (at_a_longer_pause.md) is told how often it has waited, and not how they sounded. Asked at the second look (0.9 s of silence) and at the fifth (2.3 s), as today and with the
fact of 0.546 before the silence. 40 whole lines that go on from an answer, with the comma that made the first look fail (and_then.py), and 40 broken off (whole_or_half.py's first).
`done` ends the line. `wait` holds it. `ask` ends it too: the lamp says a small "yes?", which is right for nobody who had finished, and early for somebody who thinks."""
import collections, sys, time, urllib.error
from pathlib import Path
import and_its_sound, and_then, no_marks, whole_or_half as lines

QUESTION = (Path(__file__).parents[3] / "crates/mind/src/at_a_longer_pause.md").read_text().rstrip()
LOOKS = {"the second look": ((0.5,), 0.9), "the fifth look": ((0.5, 0.9, 1.4, 1.8), 2.3)}


def silence(waited, now):
    # `told_at_a_pause` in for_me.rs, to the letter.
    return "\nThen silence." + "".join(f" After {one:.1f} s you said middle, and it stayed silent." for one in waited) + f" That is {now:.1f} s of silence now."


def cases():
    whole = [(True, no_marks.bare(words) + ",", before, sound) for over, words, before, sound, _ in and_then.cases() if over]
    return whole + [(False, words, lines.OTHERS if others else lines.WITH_IT, sound) for over, words, others, sound, _ in and_its_sound.cases() if not over and words in lines.HALF]


def main():
    count, wrong, lates, calls = {}, {}, 0, 0
    for over, words, before, sound in cases():
        for look, (waited, now) in LOOKS.items():
            for way in ("today", "with its sound"):
                behind = (and_its_sound.FACT.format(sound) if way != "today" else "") + silence(waited, now)
                try:
                    said = lines.ask(QUESTION, words + '"' + behind, before, calls == 0, closes=False)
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
                count.setdefault((over, look, way), collections.Counter())[said] += 1
                if (said == "done") != over:
                    wrong.setdefault((over, look, way), []).append(f"{words} ({said}, {sound})")
    print("| | done | wait | ask | another word |\n|---|---:|---:|---:|---:|")
    for (over, look, way), said in count.items():
        print(f"| {'whole' if over else 'broken off'}, {look}, {way} | {said['done']} | {said['wait']} | {said['ask']} | {sum(said.values()) - said['done'] - said['wait'] - said['ask']} |")
    for (over, look, way), some in wrong.items():
        print(f"\nnot {'done' if over else 'held'}, {'whole' if over else 'broken off'}, {look}, {way}: {' · '.join(some)}")
    print(f"\n{calls} calls")


def test():
    some = cases()
    assert sum(one[0] for one in some) == 40 and sum(not one[0] for one in some) == 40 and all(one[1].endswith(",") for one in some if one[0])
    assert silence((0.4,), 1.1) == "\nThen silence. After 0.4 s you said middle, and it stayed silent. That is 1.1 s of silence now."
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
