#!/usr/bin/env python3
"""behind_a_sound.py a third time, by the PM's bar of 29 Dec, 13:22 (#13122): as many finished lines as it takes for thirty that the first look doesn't know.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B behind_a_sound_3.py        at most 700 calls of one word, four at once, some two minutes
    python3 -B behind_a_sound_3.py --test

The first looks are asked in a fixed order, and it stops at the thirtieth "not known": 110 new lines, and_then.py's 40, and both once more with a comma for the last mark, as the reader wrote
"And in Japanese,". Each behind its own twelve lines of a room's talk, and with its sound, dealt out as in and_its_sound.py (86 of 100 whole ones sound so). Then behind a sound, 3 s after
their last word: as tonight, afresh, and both. The 40 broken-off lines as before. Bars: of the thirty at least 15 ended with both, and at least 10 more than as tonight; broken off at most 2 more."""
import concurrent.futures, random, sys, urllib.error
import and_its_sound, and_then, behind_a_sound as once, no_marks, ours_or_theirs as asks, still_silent, whole_or_half as lines

NEED = 30
NEW = (
    "What's the tallest building in the world?", "I'm going for a walk.", "Play that again.", "She's my sister's oldest friend.", "Do fish sleep?", "Five more minutes.", "It's Thursday, isn't it?", "Turn it off.",
    "I moved here from Porto last spring.", "How do I get red wine out of a shirt?", "The one with the long ears.", "Nobody told me about it.", "Hey Lamp, how late is it in Tokyo?", "No, the other way round.",
    "We're having guests on Saturday.", "Is there a word for that?", "My tea is cold.", "Hey Lamp, count to ten for me.", "He never writes back.", "What rhymes with orange?", "I like it better this way.",
    "Hey Lamp, don't let me forget the washing.", "Can a person live on potatoes?", "Same time tomorrow.", "It smells like rain.", "Who painted the one with the melting clocks?", "I lost my umbrella on the train.",
    "Hey Lamp, what's twelve percent of eighty?", "That's not how you spell it.", "Did I ever tell you about my grandmother's piano?", "A little to the left.", "Why is the sky darker over there?", "It's for my nephew.",
    "Hey Lamp, wake me when it's four.", "I've been sitting here for three hours.", "How many moons does Saturn have?", "Yes, both of them.", "The meeting was moved to Tuesday.", "Hey Lamp, dim the light for the film.",
    "What do you call the thing you strain pasta with?", "I'd rather have the green one.", "They sold the house.", "Is it safe to eat snow?", "Hey Lamp, tell Ana that dinner is ready.", "Only the first two.",
    "I can't read my own handwriting.", "What was that noise?", "The dentist said it's fine.", "Hey Lamp, how do you make a cat like you?", "Not really.", "It broke again this morning.", "When did they stop using lira?",
    "Hey Lamp, set the timer to half an hour.", "I'm allergic to nuts.", "Which one is heavier, gold or lead?", "Somebody parked in front of the gate.", "You were right about the soup.", "Hey Lamp, what's on my list?",
    "He's learning to juggle.", "It takes me forty minutes by bike.", "Do you know any riddles?", "The blue folder.", "I should have brought a jacket.", "Hey Lamp, is it warmer in here than outside?", "Read me the last one again.",
    "My phone is at two percent.", "How far can an owl turn its head?", "That was a long week.", "Hey Lamp, where do swallows go in the winter?", "I'll do it after lunch.", "They're both left-handed.", "What's the plural of ox?",
    "It's louder than the old one.", "Hey Lamp, remind me to breathe.", "No sugar for me.", "We met at a bus stop.", "Can you hear the wind?", "The key is under the pot.", "Hey Lamp, who was on the phone?", "I changed my mind.",
    "Is a whale bigger than a plane?", "Everybody went home already.", "Give me a hint.", "Hey Lamp, turn a bit towards the wall.", "She speaks four languages.", "It's my turn to cook.", "What's the difference between fog and mist?",
    "Two weeks from now.", "Hey Lamp, that's the wrong colour.", "I think it's the battery.", "Do I need a visa for Vietnam?", "The cat got out.", "Hey Lamp, make it a bit brighter.", "He plays the cello.", "How old is the oldest turtle?",
    "I left it on the kitchen table.", "Good idea.", "It's too quiet in here.", "Hey Lamp, what does this word mean, ephemeral?", "Because it was on sale.", "I haven't slept well.", "Are there still wild horses?", "Third floor, on the right.",
    "Hey Lamp, stop the music at eleven.", "They forgot the invoice.", "What would you do?", "I'm nearly done.", "Hey Lamp, how do I say sorry in Korean?", "The big one's mine.", "You can turn around now.")
HEAD = "In view: one person.\nSaid before, oldest first:\n"


def whole():
    draw = random.Random(63)
    some = [(words, "") for words in NEW] + [(words, before) for over, words, before, _, _ in and_then.cases() if over]
    some += [(no_marks.bare(words) + ",", before) for words, before in some]
    return [(words, HEAD + asks.room(1000 + n) + (f"\n{before}" if before else ""), draw.randint(90, 99) if draw.random() < .86 else draw.randint(3, 40)) for n, (words, before) in enumerate(some)]


def both(pool, some):
    jobs = [job for words, before, sound in some for job in ((still_silent.QUESTION, words, before, "somebody", once.TODAY), (lines.TODAY, words, before, "somebody", and_its_sound.FACT.format(sound) + once.AFRESH))]
    said = list(pool.map(lambda job: asks.ask(*job), jobs))
    return list(zip(said[::2], said[1::2]))


def main():
    every, missed, asked = whole(), [], 0
    halves = [(words, HEAD + asks.room(n), sound) for n, (over, words, _, sound, _) in enumerate(and_its_sound.cases()) if not over and words in lines.HALF]
    first = lambda one: asks.ask(lines.TODAY, one[0], one[1], "somebody", and_its_sound.FACT.format(one[2]))
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        try:
            for begin in range(0, len(every), 20):
                for one, word in zip(every[begin:begin + 20], pool.map(first, every[begin:begin + 20])):
                    if len(missed) < NEED:
                        asked += 1
                        if word not in ("done", "nothing"):
                            missed.append((*one, word))
                if len(missed) == NEED:
                    break
            ends, cuts, known = both(pool, [one[:3] for one in missed]), both(pool, halves), list(pool.map(first, halves))
        except urllib.error.HTTPError as error:
            pool.shutdown(cancel_futures=True)
            return print(f"**Refused ({error.code}): no count.**")
    ended = lambda pair: pair[0] in ("done", "ask")
    print(f"{asked} finished lines asked for {len(missed)} that the first look didn't know; it said " + " · ".join(f"{word} {sum(one[3] == word for one in missed)}" for word in sorted({one[3] for one in missed})))
    if len(missed) < NEED:
        print(f"**Fewer than {NEED}: too few to judge.**")
    print("\n| behind a sound without a word | of | as tonight | afresh | both | bar |\n|---|---:|---:|---:|---:|---|")
    today, with_it = sum(map(ended, ends)), sum(ended(pair) or pair[1] == "done" for pair in ends)
    print(f"| finished, not known at the first look: ended | {len(ends)} | {today} | {sum(pair[1] == 'done' for pair in ends)} | **{with_it}** | 15, and 10 more: {'held' if with_it >= 15 and with_it - today >= 10 and len(missed) == NEED else 'MISSED'} |")
    before, after = sum(map(ended, cuts)), sum(ended(pair) or pair[1] == "done" for pair in cuts)
    print(f"| broken off: ended | {len(cuts)} | {before} | {sum(pair[1] == 'done' for pair in cuts)} | **{after}** | 2 more: {'held' if after - before <= 2 else 'MISSED'} |")
    print(f"\n{sum(word == 'done' for word in known)} of the {len(halves)} broken off were let go at the first look already")
    print("still open with both: " + " · ".join(f"{one[0]} ({pair[0]}, {pair[1]}, {one[2]})" for one, pair in zip(missed, ends) if not ended(pair) and pair[1] != "done"))
    print("broken off and ended with both: " + " · ".join(f"{one[0]} ({pair[0]}, {pair[1]}, {one[2]})" for one, pair in zip(halves, cuts) if ended(pair) or pair[1] == "done"))
    print(asks.took())


def test():
    import contextlib, io
    every = whole()
    old = {one[1] for one in and_its_sound.cases()} | {one[1] for one in and_then.cases()}
    assert len(NEW) == len(set(NEW)) and not set(NEW) & old and len(every) == 2 * (len(NEW) + 40), (len(NEW), len(every))
    assert every[len(NEW) + 40][0] == "What's the tallest building in the world," and "somebody said" in every[len(NEW)][1]
    asks.ask = lambda question, words, before, by, behind: asks.times.append(5.0) or ("wait" if "you said middle" in behind else ("done" if words.count(" ") % 2 else "middle") if "Then no word" in behind else "middle" if words.endswith(".") else "done")
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        main()
    assert "for 30 that the first look didn't know; it said middle 30" in out.getvalue() and "| finished, not known at the first look: ended | 30 | 0 |" in out.getvalue(), out.getvalue()
    print(len(NEW), "new lines, ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
