#!/usr/bin/env python3
"""Somebody looks for a word. When does the lamp say "yes?" into it, and does it leave them longer if it's told how they sounded as they stopped?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B still_thinking.py        1,120 calls of one word, four at once, some three minutes
    python3 -B still_thinking.py --test

look_after_look.py: of 36 who broke off, 12 were spoken into within 4.9 s, all by the "ask" of the question of a longer pause (at_a_longer_pause.md). It is told the silence and how
often it has waited, and not how they sounded, which holds the unfinished at the first look. 40 broken-off lines (whole_or_half.py's first ones, not asked so before), each with its sound.
A look each half second up to 4.9 s, then one each second up to 9.9 s, each told every "middle" before it as on the lamp; as long as it waits what it is told is known beforehand, so the looks
can be asked at once. `today`, and `with its sound`: the fact of 0.546 before the silence. Spoken into: the first look that is "ask" or "done".
The far end counts as well: whoever has really given up shouldn't stand before a silent lamp."""
import collections, concurrent.futures, sys, time, urllib.error
import and_its_sound, still_silent, whole_or_half as lines

LOOKS = [round(0.9 + 0.5 * n, 1) for n in range(9)] + [5.9, 6.9, 7.9, 8.9, 9.9]
WAYS = ("today", "with its sound")


def cases():
    return [(words, lines.OTHERS if others else lines.WITH_IT, sound) for over, words, others, sound, _ in and_its_sound.cases() if not over and words in lines.HALF]


def ask(job):
    n, (words, before, sound), way, now = job
    waited = [one for one in [0.5] + [0.9 + 0.5 * k for k in range(20)] if one < now - .01]
    behind = (and_its_sound.FACT.format(sound) if way != "today" else "") + still_silent.silence(waited, now)
    for last in (False, True):
        try:
            return n, way, now, lines.ask(still_silent.QUESTION, words + '"' + behind, before, True, closes=False)
        except urllib.error.HTTPError:
            raise
        except (OSError, ValueError, KeyError):
            if last:
                return n, way, now, "nothing"
            time.sleep(5)


def main():
    some = cases()
    jobs = [(n, case, way, now) for n, case in enumerate(some) for now in LOOKS for way in WAYS]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        try:
            said = list(pool.map(ask, jobs))
        except urllib.error.HTTPError as error:
            pool.shutdown(cancel_futures=True)
            return print(f"**Refused ({error.code}): no count.**")
    lost = sum(word == "nothing" for *_, word in said)
    if lost > len(said) // 50:
        return print(f"**{lost} of {len(said)} had no answer: no count.**")
    first, words = {}, collections.Counter()
    for n, way, now, word in said:
        words[way, word] += 1
        if word in ("ask", "done"):
            first[n, way] = min(first.get((n, way), (99, "")), (now, word))
    print(f"spoken into, of {len(some)}, by\n\n| | " + " | ".join(f"{now:.1f} s" for now in LOOKS) + " |\n|---|" + "---:|" * len(LOOKS))
    for way in WAYS:
        print(f"| {way} | " + " | ".join(str(sum(first.get((n, way), (99,))[0] <= now for n in range(len(some)))) for now in LOOKS) + " |")
    print("\n" + " · ".join(f"{way}: {word} {n}" for (way, word), n in sorted(words.items())))
    tell = lambda n, way: f"{first[n, way][0]} s {first[n, way][1]}" if (n, way) in first else "not"
    print("\n" + " · ".join(f"{case[0]} (sound {case[2]}: {tell(n, WAYS[0])}, {tell(n, WAYS[1])})" for n, case in enumerate(some)))
    print(f"\n{len(said)} calls, {lost} with no answer")


def test():
    import contextlib, io
    assert len(cases()) == 40 and len(LOOKS) == 14
    seen = []
    # A made judge: "ask" from 2.4 s on, with the sound only from 5.9 s on.
    def judge(question, words, before, first, closes=True):
        seen.append(words)
        now = float(words.rsplit("That is ", 1)[1].split(" s")[0])
        return "ask" if now >= (5.9 if "How they sounded" in words else 2.4) else "wait"
    lines.ask = judge
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        main()
    rows = [line for line in out.getvalue().splitlines() if line.startswith("| today") or line.startswith("| with")]
    assert rows[0].count("| 40") == 11 and rows[1].count("| 40") == 5, rows
    last = next(one for one in seen if one.endswith("That is 2.4 s of silence now."))
    assert last.count("you said middle") == 4 and "After 1.9 s you said middle" in last, last
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
