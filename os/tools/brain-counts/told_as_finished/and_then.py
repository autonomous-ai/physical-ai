#!/usr/bin/env python3
"""A short question that goes on from the answer before it ("And in Japanese?"): is it taken for finished, by today's words and with how it sounded?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B and_then.py        120 calls, no thinking, one word each, one at a time
    python3 -B and_then.py --test

On the lamp "And in Japanese?" stood open for 5.4 and 3.3 s, as "in the middle" (#13080, 29 Dec). 40 such questions, each behind its own exchange, and 20 broken off that
begin the same way. Asked as at the first look at a pause: as on 5a6dec2bbd, and with the fact of 0.546 behind it. The sound's number is dealt out as in and_its_sound.py, as often
wrong as on real people: 6 of the 40 whole ones are told as unfinished, 1 of the 20 broken-off ones as finished. All lines are invented."""
import random, sys, time, urllib.error
import and_its_sound, whole_or_half as lines

# What they asked, what the lamp said, and then what goes on from it: whole, whole, and one broken off.
TALKS = (
    ("How do you say thank you in Italian?", "Grazie.", "And in Japanese?", "What about Greek?", "And in."),
    ("What's the weather tomorrow?", "Rain until noon, then clearing up.", "And on Sunday?", "How about the wind?", "And what about the."),
    ("How far is the moon?", "About 384,000 kilometres.", "And the sun?", "In miles?", "And how far is the."),
    ("Who wrote Hamlet?", "Shakespeare, around 1600.", "And Faust?", "Where?", "And who wrote the."),
    ("How long do I boil an egg?", "Seven minutes for a soft middle.", "And a hard one?", "From cold water?", "And if I want it."),
    ("What time is it in New York?", "Just after ten in the evening.", "And in Sydney?", "What about London?", "And in the."),
    ("Set a timer for ten minutes.", "Ten minutes, starting now.", "And one for twenty.", "Make it fifteen.", "And another one for."),
    ("Is the pharmacy open?", "Yes, until eight tonight.", "And on Saturdays?", "The one by the station?", "And is the one by the."),
    ("What's seven times eight?", "Fifty-six.", "And times nine?", "Plus four?", "And if you add the."),
    ("Turn your light blue.", "There, blue.", "A bit darker.", "And now green.", "And now a little more."),
    ("What's a group of crows called?", "A murder.", "And of owls?", "Really?", "And what do you call a."),
    ("Who won the race?", "The Dutch team, by two seconds.", "And second?", "Who was third?", "And who came."),
    ("How many people live in Norway?", "About five and a half million.", "And in Sweden?", "More than in Denmark?", "And how many of them."),
    ("When does the train leave?", "At 9:14, from platform three.", "And the next one?", "From where?", "And when does the one to."),
    ("What does ubiquitous mean?", "That something is everywhere at once.", "And ephemeral?", "Can you spell it?", "And what does it."),
    ("Remind me at six to call Tom.", "I'll remind you at six.", "And at seven, too.", "Better at five.", "And also to."),
    ("What's the capital of Peru?", "Lima.", "And of Chile?", "Is it big?", "And what's the capital of."),
    ("Play something quiet.", "Here's some piano.", "Something else.", "And louder.", "And maybe something with."),
    ("How old is the oldest tree?", "Nearly five thousand years.", "And in Europe?", "Which one?", "And how tall is."),
    ("Is a tomato a fruit?", "It is, though we cook it as a vegetable.", "And a cucumber?", "And rhubarb?", "And what about a."),
)


def cases():
    out = []
    for over, picked, wrong in ((True, [(talk, talk[n]) for talk in TALKS for n in (2, 3)], 6), (False, [(talk, talk[4]) for talk in TALKS], 1)):
        draw = random.Random(60 + over)
        misheard = set(draw.sample(range(len(picked)), wrong))
        for n, (talk, words) in enumerate(picked):
            right = n not in misheard
            out.append((over, words, f'- 9 s ago, somebody said: "{talk[0]}"\n- 5 s ago, you said: "{talk[1]}"', draw.randint(90, 99) if over == right else draw.randint(3, 40), right))
    return out


def main():
    count, wrong, lates, calls = {}, {}, 0, 0
    for over, words, before, sound, right in cases():
        for way in ("today", "with its sound"):
            try:
                said = and_its_sound.ask(words, before, and_its_sound.FACT.format(sound) if way != "today" else "", calls == 0)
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
        print(f"| {'goes on from the answer, whole' if over else 'the same, broken off'}, {way} | {by[True][0] + by[False][0]} of {by[True][1] + by[False][1]} | {by[True][0]} of {by[True][1]} | {by[False][0]} of {by[False][1]} |")
    for (over, way), some in wrong.items():
        print(f"\nwrong, {'whole' if over else 'broken off'}, {way}: {' · '.join(some)}")
    print(f"\n{calls} calls")


def test():
    some = cases()
    assert len(some) == 60 and sum(one[0] for one in some) == 40 and len({one[1] for one in some}) >= 56
    assert sum(not one[4] for one in some if one[0]) == 6 and sum(not one[4] for one in some if not one[0]) == 1
    assert all((one[3] >= 90) == (one[0] == one[4]) for one in some)
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
