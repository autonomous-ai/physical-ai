#!/usr/bin/env python3
"""Somebody stops in the middle and thinks for five seconds. With one look after the other, how many are spoken into, and when: today, and with the first question afresh beside it?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B look_after_look.py        up to 1,100 calls of one word, two at a time, some five minutes
    python3 -B look_after_look.py --test

asked_afresh.py asked at two looks; the lamp looks again about each half second for as long as it is silent, and every look is one more chance for a wrong "done".
40 broken-off lines that count hadn't (whole_or_half.py's fresh ones), each with its sound. The first look as on the lamp; of those that are "middle" there one look each half second
from 0.9 s to 4.9 s. `today`: the question of a longer pause, told each "middle". `the mend`: that one, and the first question afresh with the sound and the silence; either ends it.
Both questions are asked at each look until both have ended the line, so both ways are reckoned from the same answers."""
import collections, concurrent.futures, sys, time, urllib.error
import and_its_sound, asked_afresh, whole_or_half as lines

LOOKS = [0.9 + 0.5 * n for n in range(9)]


def cases():
    return [(words, lines.OTHERS if others else lines.WITH_IT, sound) for over, words, others, sound, _ in and_its_sound.cases() if not over and words in lines.FRESH_HALF]


def main():
    calls, left = collections.Counter(), []

    def ask(question, words, before):
        for _ in range(2):
            calls["all"] += 1
            try:
                return lines.ask(question, words, before, calls["all"] == 1, closes=False)
            except urllib.error.HTTPError:
                raise
            except (OSError, ValueError, KeyError) as error:
                left.append(type(error).__name__)
                time.sleep(20)
        raise TimeoutError("two in a row had no answer")

    rows, over_at_once = [], 0
    try:
        with concurrent.futures.ThreadPoolExecutor(1) as beside:
            for words, before, sound in cases():
                if ask(lines.TODAY, words + '"' + and_its_sound.FACT.format(sound), before) == "done":
                    over_at_once += 1
                    continue
                waited, today, afresh = [0.5], None, None
                for now in LOOKS:
                    # As on the lamp both at once; one that has ended the line isn't asked again.
                    other = None if afresh else beside.submit(ask, *asked_afresh.asked("afresh, and its sound", words, sound, waited, now), before)
                    if not today and (said := ask(*asked_afresh.asked("today", words, sound, waited, now), before)) in ("done", "ask"):
                        today = (now, said)
                    if other and other.result() == "done":
                        afresh = (now, "done, afresh")
                    if today and afresh:
                        break
                    waited.append(now)
                rows.append((words, sound, today, min(filter(None, (today, afresh)), default=None)))
    except (urllib.error.HTTPError, TimeoutError) as error:
        return print(f"**{error}: no count.**")
    print(f'let go at the first look: {over_at_once} of {over_at_once + len(rows)}. Of the other {len(rows)}, spoken into by\n\n| | ' + " | ".join(f"{now:.1f} s" for now in LOOKS) + " |\n|---|" + "---:|" * len(LOOKS))
    for way, which in (("today", 2), ("**the mend**", 3)):
        print(f"| {way} | " + " | ".join(str(sum(row[which] is not None and row[which][0] <= now + .01 for row in rows)) for now in LOOKS) + " |")
    print("\nspoken into: " + " · ".join(f"{words} (sound {sound}; today {f'{today[0]:.1f} s {today[1]}' if today else 'not'}; the mend {f'{mend[0]:.1f} s {mend[1]}'})" for words, sound, today, mend in rows if mend))
    print(f"\n{calls['all']} calls, {len(left)} asked twice")


def test():
    import contextlib, io
    assert len(cases()) == 40 and [round(now, 1) for now in LOOKS][::8] == [0.9, 4.9]
    # A made judge: "middle" first; its longer question says "ask" from 3.9 s on, the one afresh "done" at 1.9 s.
    lines.ask = lambda question, words, before, first, closes=True: "middle" if "ilence" not in words else ("ask" if "3.9 s of silence" in words else "wait") if "you said middle" in words else "done" if "1.9 s now" in words else "middle"
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        main()
    text = out.getvalue()
    assert "| today | 0 | 0 | 0 | 0 | 0 | 0 | 40 | 40 | 40 |" in text and "| **the mend** | 0 | 0 | 40 | 40 | 40 | 40 | 40 | 40 | 40 |" in text, text
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
