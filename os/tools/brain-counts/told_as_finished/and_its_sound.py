#!/usr/bin/env python3
"""Does the judge at a pause let fewer broken-off lines go when it is told how it sounded, and does it still know a whole one?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B and_its_sound.py        320 calls, no thinking, one word each, one at a time
    python3 -B and_its_sound.py --test

The 160 lines of whole_or_half.py and today's question, once as today and once with one fact behind the line: what Smart Turn makes of the sound.
Nobody spoke these lines, so its number is dealt out as often right and wrong as on real people (os/docs/endpoint-detection.md: 1,167 clips held out,
200 ms after the last sound): of 100 finished ones it says so of 86, of 100 broken off of 5. So 11 whole lines of 80 are told as unfinished here, and 4 broken-off ones as finished;
those stand in a column of their own. A cut is a "done" and nothing else: at "middle" and "another" the line stays open."""
import json, random, sys, time, urllib.error
import whole_or_half as lines

FACT = "\nHow they sounded as they stopped, by the melody of their voice alone and not by the words: {} of 100 that they had finished."


def cases():
    """Kind, whether it is over, words, what stands before it, and the number its sound got, and whether that is right."""
    out = []
    for over, sets, wrong in ((True, (lines.WHOLE, lines.FRESH_WHOLE), 11), (False, (lines.HALF, lines.FRESH_HALF), 4)):
        draw = random.Random(6 + over)
        every = [(words, n % 2) for some in sets for n, words in enumerate(some)]
        misheard = set(draw.sample(range(len(every)), wrong))
        for n, (words, others) in enumerate(every):
            right = n not in misheard
            out.append((over, words, others, draw.randint(90, 99) if over == right else draw.randint(3, 40), right))
    return out


def main():
    count, wrong, lates, calls = {}, {}, 0, 0
    for over, words, others, sound, right in cases():
        for way in ("today", "with its sound"):
            before = lines.OTHERS if others else lines.WITH_IT
            try:
                # The fact stands behind the line, as what is told of a silence does.
                said = ask(words, before, FACT.format(sound) if way != "today" else "", calls == 0)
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
            row = count.setdefault((over, way), {True: [0, 0], False: [0, 0]})[right]
            row[0], row[1] = row[0] + (said == "done"), row[1] + 1
            if (said == "done") != over:
                wrong.setdefault((over, way), []).append(f"{words} ({said}{'' if way == 'today' else f', {sound}'})")
    print('| | "done" | where the sound is right | where it is wrong |\n|---|---:|---:|---:|')
    for (over, way), by in count.items():
        print(f"| {'whole' if over else 'broken off'}, {way} | {by[True][0] + by[False][0]} of {by[True][1] + by[False][1]} | {by[True][0]} of {by[True][1]} | {by[False][0]} of {by[False][1]} |")
    for (over, way), some in wrong.items():
        print(f"\nwrong, {'whole' if over else 'broken off'}, {way}: {' · '.join(some)}")
    print(f"\n{calls} calls")


def ask(words, before, fact, first):
    # whole_or_half.ask closes the line with a quote mark: what comes behind it goes in by the words.
    return lines.ask(lines.TODAY, words + ('"' + fact if fact else ""), before, first, closes=not fact)


def test():
    some = cases()
    assert len(some) == 160 and sum(not one[4] for one in some if one[0]) == 11 and sum(not one[4] for one in some if not one[0]) == 4
    assert all((one[3] >= 90) == (one[0] == one[4]) for one in some)
    seen = []

    class Reply:
        def __enter__(self): return self
        def __exit__(self, *_): pass
        def read(self, *_): return b'{"choices": [{"message": {"content": "done"}}]}'
    lines.urllib.request.urlopen = lambda request, timeout: seen.append(json.loads(request.data)["messages"][1]["content"]) or Reply()
    lines.os.environ.update(TALK="m", LAMP_SENSOR_RELAY_BASE="http://127.0.0.1", LAMP_SENSOR_RELAY_KEY="k")
    assert ask("Why?", "- nothing", "", True) == "done" and ask("Why?", "- nothing", FACT.format(96), True) == "done"
    assert seen[0].endswith('somebody said: "Why?"') and seen[1].endswith('said: "Why?"' + FACT.format(96)), seen
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
