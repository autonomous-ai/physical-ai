#!/usr/bin/env python3
"""The judge said "middle" and it stays silent. Asked the first question afresh, told the silence and how they sounded, and nothing of its own answer: does it come off it?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B asked_afresh.py        some 640 calls, no thinking, one word each, one at a time, some six minutes
    python3 -B asked_afresh.py --test

As on the lamp: each line gets the first look first, with how it sounded (0.546), and only one that is "middle" there is looked at again, at 0.9 s and at 2.3 s of silence.
  today                   the question of a longer pause, told each "middle" it said (still_silent.py found that it then says "wait" 39 times of 40)
  afresh                  the first question, with the silence as long as it is now (core-loop-m2's, 28 Dec: whole ones 30 -> 35 of 40, broken-off ones held 36 -> 32)
  afresh, and its sound   the same, with how they sounded before the silence
120 whole lines, each with a comma for its last mark, as the reader wrote "And in Japanese," (whole_or_half.py's 80, and_then.py's 40), and 60 broken off.
A line is let go by "done", and by "ask", where the lamp says "yes?" into it."""
import collections, sys, time, urllib.error
import and_its_sound, and_then, no_marks, still_silent, whole_or_half as lines

LOOKS = still_silent.LOOKS
WAYS = ("today", "afresh", "afresh, and its sound")


def asked(way, words, sound, waited, now):
    """The question, and the words with what stands behind them."""
    if way == "today":
        return still_silent.QUESTION, words + '"' + still_silent.silence(waited, now)
    return lines.TODAY, words + '"' + (and_its_sound.FACT.format(sound) if way != "afresh" else "") + f"\nThen silence, {now:.1f} s now."


def cases():
    fresh = [(over, words, lines.OTHERS if others else lines.WITH_IT, sound) for over, words, others, sound, _ in and_its_sound.cases() if over or words in lines.HALF]
    some = fresh + [(over, words, before, sound) for over, words, before, sound, _ in and_then.cases()]
    return [(over, no_marks.bare(words) + "," if over else words, before, sound) for over, words, before, sound in some]


def main():
    first, count, both, wrong, left = collections.Counter(), {}, {}, {}, []

    def ask(question, words, before):
        for _ in range(2):
            try:
                return lines.ask(question, words, before, not first, closes=False)
            except urllib.error.HTTPError:
                raise
            except (OSError, ValueError, KeyError) as error:
                left.append(type(error).__name__)
                time.sleep(20)
        raise TimeoutError("two in a row had no answer")

    try:
        for over, words, before, sound in cases():
            said = ask(lines.TODAY, words + '"' + and_its_sound.FACT.format(sound), before)
            first[over, said] += 1
            if said != "middle":
                continue
            for way in WAYS:
                gone = False
                for look, (waited, now) in LOOKS.items():
                    said = ask(*asked(way, words, sound, waited, now), before)
                    count.setdefault((over, look, way), collections.Counter())[said] += 1
                    gone |= said in ("done", "ask")
                both.setdefault((over, way), []).append(gone)
                if gone != over:
                    wrong.setdefault((over, way), []).append(f"{words} ({sound})")
    except (urllib.error.HTTPError, TimeoutError) as error:
        return print(f"**{error}: no count.**")
    print("the first look, with how it sounded: " + " · ".join(f"{'whole' if over else 'broken off'} {said} {n}" for (over, said), n in sorted(first.items(), reverse=True)))
    print('\nof those that were "middle" there:\n\n| | done | ask | stays open |\n|---|---:|---:|---:|')
    for (over, look, way), said in sorted(count.items(), key=lambda one: (not one[0][0], list(LOOKS).index(one[0][1]), WAYS.index(one[0][2]))):
        print(f"| {'whole' if over else 'broken off'}, {look}, {way} | {said['done']} | {said['ask']} | {sum(said.values()) - said['done'] - said['ask']} |")
    print("\n| let go at one of the two looks | " + " | ".join(WAYS) + " |\n|---|---:|---:|---:|")
    for over in (True, False):
        print(f"| {'whole' if over else 'broken off'} | " + " | ".join(f"{sum(both.get((over, way), []))} of {len(both.get((over, way), []))}" for way in WAYS) + " |")
    for (over, way), some in wrong.items():
        print(f"\n{'still open, whole' if over else 'let go, broken off'}, {way}: {' · '.join(some)}")
    print(f"\n{sum(first.values()) + sum(sum(said.values()) for said in count.values())} calls, {len(left)} asked twice")


def test():
    some = cases()
    assert sum(one[0] for one in some) == 120 and sum(not one[0] for one in some) == 60 and all(one[1].endswith(",") for one in some if one[0])
    question, words = asked("afresh, and its sound", "And in Japanese,", 95, (0.5,), 0.9)
    assert question == lines.TODAY and words.startswith('And in Japanese,"\nHow they sounded') and words.endswith("95 of 100 that they had finished.\nThen silence, 0.9 s now."), words
    assert "middle" not in asked("afresh", "And", 95, (0.5,), 0.9)[1] and "you said middle" in asked("today", "And", 95, (0.5,), 0.9)[1]
    # A whole run by a made judge: "middle" first, "wait" where its own answer is told, "done" where the sound is.
    import contextlib, io
    lines.ask = lambda question, words, before, first, closes=True: "wait" if "you said middle" in words else "done" if "Then silence" in words and "How they" in words else "middle"
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        main()
    assert "| whole | 0 of 120 | 0 of 120 | 120 of 120 |" in out.getvalue() and "| broken off | 0 of 60 | 0 of 60 | 60 of 60 |" in out.getvalue(), out.getvalue()
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
