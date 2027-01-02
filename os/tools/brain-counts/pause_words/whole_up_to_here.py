#!/usr/bin/env python3
"""Somebody was called finished, and words went on coming. Told so, does the model see whether another person speaks on?

    PAI_SENSOR_RELAY_BASE=… PAI_SENSOR_RELAY_KEY=… TALK=… python3 -B whole_up_to_here.py        140 calls, no thinking, one word each, one at a time
    python3 -B whole_up_to_here.py --test                                                     no call: the lines, and what is asked of the first

Among others the mind says "done" of a caller some 1.5 s behind their last word, and the next person has begun by then. With their first word that
"done" is forgotten (`Call::done_with`), and at the next pause the question is asked of all the words as if nobody had called any of them whole. On the
lamp 14 of 85 calls stood open some 3 s longer for it (`among-30`, three plays, hear-m2 on #13470, 2 January).

Each case is asked twice: `today`, as `finished` asks at a first pause, and `told`, with two facts more that the lamp has: up to where it had been called
done, and how long after that the words went on. The question itself stays as it is, word for word.

`another`, 30: a whole request, and somebody else's words behind it. Right is "another". "done" ends the line as well, with the other's words in it.
`goes on, over`, 15, and `goes on, not over`, 15: the same person adds something to a whole sentence. Right is "done" and "middle". "another" is the harm: what
they added would be taken for somebody else's.
`called, then asks`, 10: "Hey Lamp." or a word more, and what they want behind the breath. Right is "done".
The pauses in between are the same list in the first two halves, so that no length gives it away. Behind half of each stand two people's words, behind the others an exchange with
the lamp. All lines are invented.

Bars, set before any run, for `told`:
- `another`: 20 of 30, and 8 more than `today`;
- "another" said of somebody who goes on themselves: at most 1 of 30;
- … and never of those who had only called;
- of those who go on, as many right as `today`, less 2.
Fewer than 27 answers in a half: no verdict. Two in a row without an answer end the count, a refusal at once."""
import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

QUESTION = (Path(__file__).resolve().parents[3] / "crates/mind/src/at_a_pause_yours.md").read_text(encoding="utf-8").rstrip()
GAPS = (0.2, 0.3, 0.5, 0.4, 0.8, 0.2, 1.1, 0.3, 0.6, 0.4, 1.5, 0.5, 0.3, 0.7, 0.2)
LAMP = '- 14 s ago, somebody said: "Hey Lamp, are you awake?"\n- 11 s ago, you said: "Yes, I\'m here."'
OTHERS = (
    '- 21 s ago, voice 1 said: "Did you get the tickets?"\n- 17 s ago, voice 2 said: "Two of them, for eight o\'clock."',
    '- 19 s ago, voice 1 said: "The printer is broken again."\n- 15 s ago, voice 2 said: "I called them this morning."',
    '- 23 s ago, voice 1 said: "How was your weekend?"\n- 16 s ago, voice 2 said: "We were at the lake, it was lovely."',
)
ANOTHER = (
    ("Hey Lamp, what's the weather tomorrow?", "So I told him we'd meet at the station."), ("Hey Lamp, set a timer for ten minutes.", "No, the blue one was much nicer."),
    ("Hey Lamp, how tall is the Eiffel Tower?", "Did she say when she's coming back?"), ("Hey Lamp, turn the light down a bit.", "And then the train just stopped in the middle of nowhere."),
    ("Hey Lamp, what do bees do in the winter?", "I think the meeting got moved to three."), ("Hey Lamp, how do you say thank you in Finnish?", "Yeah, exactly, that's what I said to her."),
    ("Hey Lamp, who painted the Mona Lisa?", "Can you pass me the salt?"), ("Hey Lamp, what's the capital of Norway?", "It was so cold up there, you wouldn't believe it."),
    ("Hey Lamp, add milk to the shopping list.", "My cousin had the same problem with her car."), ("Hey Lamp, what time is it?", "And he never called back, can you imagine?"),
    ("Hey Lamp, tell me a joke.", "We should paint the kitchen before they come."), ("Hey Lamp, how long do I boil an egg?", "He's been working there since May."),
    ("Hey Lamp, what's seven times eighteen?", "I didn't like the ending, to be honest."), ("Hey Lamp, is it going to rain today?", "Well, you could ask Peter about that."),
    ("Hey Lamp, how far away is the moon?", "The soup needs another ten minutes."), ("Hey Lamp, wake me at seven tomorrow.", "No way, he really did that?"),
    ("Hey Lamp, why is the sky blue?", "And I still haven't got the money back."), ("Hey Lamp, what's on my calendar tomorrow?", "They moved to a bigger flat last month."),
    ("Hey Lamp, play something quiet.", "Who's picking up the kids today?"), ("Hey Lamp, how many legs does a spider have?", "I'll send you the pictures tonight."),
    ("Hey Lamp, what does a fox eat?", "That shop closed years ago."), ("Hey Lamp, remind me to call the bank at four.", "So are you going to the party or not?"),
    ("Hey Lamp, how do I get wax off a table?", "The dentist said it's nothing serious."), ("Hey Lamp, which is bigger, Peru or Chile?", "Then we took the bus instead."),
    ("Hey Lamp, make it a bit warmer, please.", "She's got a new dog, a really small one."), ("Hey Lamp, how old is the universe?", "I left my umbrella in the office."),
    ("Hey Lamp, what's a good name for a goldfish?", "They want us to work on Saturday."), ("Hey Lamp, how do you spell necessary?", "Honestly, I'd rather stay at home."),
    ("Hey Lamp, who won the match last night?", "You have to turn left behind the church."), ("Hey Lamp, can you hear me?", "We ran out of coffee again."),
)
OVER = (
    ("Hey Lamp, what's the weather tomorrow?", "In Hanoi, I mean."), ("Hey Lamp, set a timer for ten minutes.", "No, make it fifteen."), ("Hey Lamp, play something quiet.", "I have a headache."),
    ("Hey Lamp, how long do I boil an egg?", "I like them soft."), ("Hey Lamp, add milk to the shopping list.", "And two lemons."), ("Hey Lamp, turn the light down a bit.", "It's too bright for my eyes."),
    ("Hey Lamp, tell me a joke.", "But not the one with the bear again."), ("Hey Lamp, who painted the Mona Lisa?", "Was it Leonardo?"), ("Hey Lamp, what does a fox eat?", "There's one in our garden."),
    ("Hey Lamp, wake me at seven tomorrow.", "And tell me then that I have to call my mother."), ("Hey Lamp, is it going to rain today?", "I want to hang out the washing."),
    ("Hey Lamp, what's a good name for a goldfish?", "He's orange and a bit fat."), ("Hey Lamp, how far away is the moon?", "And how long would it take to walk there?"),
    ("Hey Lamp, I finished the report.", "It took me three weeks."), ("Hey Lamp, how do I get wax off a table?", "We had candles last night."),
)
NOT_OVER = (
    ("Hey Lamp, what's the weather tomorrow?", "And can you also."), ("Hey Lamp, set a timer for ten minutes.", "And when it's done, tell me to."), ("Hey Lamp, play something quiet.", "Maybe the one with the."),
    ("Hey Lamp, how long do I boil an egg?", "Because I always."), ("Hey Lamp, add milk to the shopping list.", "And, um."), ("Hey Lamp, turn the light down a bit.", "And make it more like."),
    ("Hey Lamp, tell me a joke.", "Something about a."), ("Hey Lamp, who painted the Mona Lisa?", "And who was the man that."), ("Hey Lamp, what does a fox eat?", "I'm asking because there's."),
    ("Hey Lamp, wake me at seven tomorrow.", "Or no, wait, make it."), ("Hey Lamp, is it going to rain today?", "I wanted to go to the."), ("Hey Lamp, what's a good name for a goldfish?", "I was thinking of."),
    ("Hey Lamp, how far away is the moon?", "And if I could drive there, how."), ("Hey Lamp, I finished the report.", "And now I have to."), ("Hey Lamp, how do I get wax off a table?", "It's the old wooden one that my."),
)
# Builder 4's: what was cut off most on the lamp by the change that used a late "done" and asked nobody (Hear 2, 2 January).
CALLED = (
    ("Hey Lamp.", "What's the capital of Norway?"), ("Hey Lamp.", "Can you set a timer for ten minutes?"), ("Hey Lamp.", "How tall is a giraffe?"), ("Hey Lamp.", "I've had such a long day."),
    ("Hey Lamp.", "Did you see where I put my keys?"), ("Hey Lamp.", "Turn the light down, please."), ("Hey Lamp, good morning.", "What's the weather like today?"), ("Hey Lamp, listen.", "I need to be at the station by six."),
    ("Hey Lamp, can you help me?", "I'm looking for a word that means very tired."), ("Hey Lamp, one question.", "Do fish sleep?"),
)
KINDS = (("another", "another", ANOTHER), ("goes on, over", "done", OVER), ("goes on, not over", "middle", NOT_OVER),
         ("called, then asks", "done", CALLED))


def told(first, then, gap, before, way):
    text = f'In view: one person.\nSaid before, oldest first:\n{before}\nJust now, somebody said: "{first} {then}"'
    if way == "told":
        text += f'\nAs they had said "{first}" you called them done. {gap:.1f} s after that the words "{then}" came.'
    return text


def cases():
    for kind, wants, lines in KINDS:
        for n, (first, then) in enumerate(lines):
            before = OTHERS[n // 2 % len(OTHERS)] if n % 2 else LAMP
            yield kind, wants, first, then, GAPS[n % len(GAPS)], before


def ask(text, first):
    body = {"model": os.environ["TALK"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 20,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["PAI_SENSOR_RELAY_BASE"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "whole-up-to-here-count", "Authorization": f"Bearer {os.environ['PAI_SENSOR_RELAY_KEY']}"})
    with urllib.request.urlopen(request, timeout=60 if first else 20) as reply:
        word = re.search(r"[A-Za-z]+", json.load(reply)["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def verdict(said):
    """`said`: (kind, way) to the words answered, in the order of the cases."""
    right = {(kind, way): said.get((kind, way), []).count(wants) for kind, wants, _ in KINDS for way in ("today", "told")}
    going = ("goes on, over", "goes on, not over")
    answered = [len(said.get(("another", way), [])) for way in ("today", "told")]
    answered += [sum(len(said.get((kind, way), [])) for kind in going) for way in ("today", "told")]
    if min(answered) < 27:
        return "NO VERDICT: too few answers"
    if min(len(said.get(("called, then asks", way), [])) for way in ("today", "told")) < 9:
        return "NO VERDICT: too few answers"
    harm = sum(said[(kind, "told")].count("another") for kind in going)
    called = said[("called, then asks", "told")].count("another")
    as_many = sum(right[(kind, "told")] for kind in going) >= sum(right[(kind, "today")] for kind in going) - 2
    seen = right[("another", "told")]
    bars = {"another is seen": seen >= 20 and seen >= right[("another", "today")] + 8, "nobody who goes on is taken for another": harm <= 1, "nor anybody who had only called": called == 0,
            "who goes on is known as today": as_many}
    return ("HELD" if all(bars.values()) else "MISSED") + ": " + " · ".join(f"{bar}: {'yes' if held else 'no'}" for bar, held in bars.items())


def main():
    said, lates, calls = {}, 0, 0
    for kind, wants, first, then, gap, before in cases():
        for way in ("today", "told"):
            try:
                word = ask(told(first, then, gap, before, way), calls == 0)
            except urllib.error.HTTPError as error:
                sys.exit(f"**Refused ({error.code}): no count.**")
            except (OSError, ValueError, KeyError) as error:
                lates += 1
                print(f"left out, {way}, {kind}: {type(error).__name__}", flush=True)
                if lates == 2:
                    sys.exit("**Two in a row had no answer: no count.**")
                time.sleep(20)
                continue
            lates, calls = 0, calls + 1
            said.setdefault((kind, way), []).append(word)
            if word != wants:
                print(f"{way}, {kind}: {first} | {then} ({word})", flush=True)
    print("\n| | asked | done | middle | another | anything else |\n|---|---|---:|---:|---:|---:|")
    for kind, wants, _ in KINDS:
        for way in ("today", "told"):
            words = said.get((kind, way), [])
            of = [words.count(word) for word in ("done", "middle", "another")]
            print(f"| {kind}, right is {wants} | {way} | {of[0]} | {of[1]} | {of[2]} | {len(words) - sum(of)} |")
    print(f"\n**{verdict(said)}**\n\n{calls} calls")


def test():
    all_of = list(cases())
    assert [len(lines) for _, _, lines in KINDS] == [30, 15, 15, 10] and len({(first, then) for _, _, first, then, _, _ in all_of}) == 70
    gaps = [[gap for kind, *_, gap, _ in all_of if kind in of] for of in (("another",), ("goes on, over", "goes on, not over"))]
    assert sorted(gaps[0]) == sorted(gaps[1]), "the same pauses in both halves"
    assert QUESTION.endswith("done, middle or another.")
    good = {(kind, way): [wants] * len(lines) for kind, wants, lines in KINDS for way in ("today", "told")}
    good[("another", "today")] = ["middle"] * 30
    assert verdict(good).startswith("HELD")
    for kind, way, words in (("another", "told", ["another"] * 19 + ["done"] * 11), ("another", "today", ["another"] * 23 + ["middle"] * 7), ("goes on, over", "told", ["another"] * 2 + ["done"] * 13),
                             ("goes on, not over", "told", ["done"] * 3 + ["middle"] * 12), ("called, then asks", "told", ["another"] + ["done"] * 9)):
        assert verdict({**good, (kind, way): words}).startswith("MISSED"), (kind, way)
    assert verdict({**good, ("another", "told"): ["another"] * 26}).startswith("NO VERDICT")
    print(told(*all_of[1][2:], "told"))
    print("\ntest: ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
