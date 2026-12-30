#!/usr/bin/env python3
"""They had finished, and then a neighbour said a word. Told that it had said "done" there, does the question at a pause still know whose the last words are?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B done_before.py        150 calls, no thinking, one word each, one at a time
    python3 -B done_before.py --test

Among many voices the first caller waited two minutes (#13196, 8213010075, 30 Dec): judged as finished after 0.9 s, and with each word of somebody else's asked afresh, over all the words. Three lines were judged on for 44 to 103 s after the
first "finished", and at a later pause of each the answer was "middle". Nobody told the model what it had said.
- `today`  the program's question, and the words as they stand
- `told`   and behind them: up to where it had said done, and that the words after that were said since
- `both`   and one sentence more in the question, beside the one about an earlier "middle"

- `neighbour` 20: a caller who was done, and somebody else's words behind that. Right: done or another
- `goes on` 20: the caller goes on, and stops in the middle of it. Right: middle. Done or another there, and the lamp answers into their sentence
- `and more` 10: the caller goes on, and is done with that too. Right: done. Another, and half of what they want isn't heard

Bars, set before any call (the first two are the owner's of `pai-mind`, 8213104533), for a new way against `today`:
 - `neighbour` right in 5 more at least · `goes on` right in no fewer · `and more` right in no fewer
Held by both, the shorter one is taken, `told`. On our Qwen, so a hint; the lamp decides. Every line is invented."""
import importlib.util
import pathlib
import sys
import time
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("whole_or_half", HERE / "whole_or_half.py")
W = importlib.util.module_from_spec(spec)
spec.loader.exec_module(W)

BEFORE_IT = "If you said middle before and it stayed silent, you are told so."
SENTENCE = "If you said done before and more words came, you are told so: they may have more to say, or somebody else has spoken since."
TOLD = '"\nAt a pause before this one the words were: "{done}" You said done. The words behind those were said since.'
# What they had said as they were done, and what came behind it.
NEIGHBOUR = [("Hey Lamp, how far away is the moon?", "So I told him that."), ("Hey Lamp, what's the capital of Peru?", "No, the blue folder."), ("Hey Lamp, set a timer for ten minutes.", "And did she call back?"), ("Hey Lamp, what do bees do in the winter?", "I'm not sure we."),
             ("Hey Lamp, turn your light down a bit.", "It was on Tuesday, I think."), ("Hey Lamp, who wrote Moby Dick?", "Can you pass me the."), ("Hey Lamp, how old do cats get?", "Yeah."), ("Hey Lamp, what's twelve times eleven?", "They said the train."),
             ("Hey Lamp, is it going to rain today?", "Look, that's what I."), ("Hey Lamp, remind me at four to call the bank.", "Oh really?"), ("Hey Lamp, how do you say cheese in Italian?", "The second floor, on the."), ("Hey Lamp, what's the tallest building in the world?", "Because of the budget."),
             ("Hey Lamp, what time is it?", "And then we had to."), ("Hey Lamp, how many legs does a crab have?", "Send it to Peter first."), ("Hey Lamp, tell me something about owls.", "Right, right."), ("Hey Lamp, what's the boiling point of milk?", "He never answers his."),
             ("Hey Lamp, look at the window.", "Two coffees, please."), ("Hey Lamp, how long is the Nile?", "We could also ask."), ("Hey Lamp, good morning!", "Did you see the game?"), ("Hey Lamp, what's in a pancake?", "It's in the other.")]
GOES_ON = [("Hey Lamp, how far away is the moon?", "And how long would it take to."), ("Hey Lamp, set a timer for ten minutes.", "And when it's over, could you."), ("Hey Lamp, tell me a story.", "But not the one about."), ("Hey Lamp, what's the capital of Peru?", "I mean, not the."),
           ("Hey Lamp, turn your light down a bit.", "And make it a little more."), ("Hey Lamp, who wrote Moby Dick?", "Was that the same one who."), ("Hey Lamp, how old do cats get?", "Because ours is already."), ("Hey Lamp, I'm hungry.", "What could I cook with."),
           ("Hey Lamp, is it going to rain today?", "I have to know whether I."), ("Hey Lamp, remind me at four to call the bank.", "And at five I have to."), ("Hey Lamp, how do you say cheese in Italian?", "And how do you say."), ("Hey Lamp, look at this.", "Do you think it's a."),
           ("Hey Lamp, what time is it?", "I only ask because."), ("Hey Lamp, my sister is coming tomorrow.", "She always wants to."), ("Hey Lamp, tell me something about owls.", "Something that nobody."), ("Hey Lamp, what's a good present for a boy?", "He's turning six, and he."),
           ("Hey Lamp, how long is the Nile?", "And is it longer than."), ("Hey Lamp, I can't sleep.", "Maybe you could tell me."), ("Hey Lamp, good morning!", "What do I have to."), ("Hey Lamp, what's in a pancake?", "Is it milk or.")]
AND_MORE = [("Hey Lamp, how far away is the moon?", "And the sun?"), ("Hey Lamp, set a timer for ten minutes.", "No, make it twelve."), ("Hey Lamp, tell me a story.", "A short one, please."), ("Hey Lamp, turn your light down a bit.", "And make it warmer."), ("Hey Lamp, how old do cats get?", "Ours is fourteen."),
            ("Hey Lamp, remind me at four to call the bank.", "And at five to water the plants."), ("Hey Lamp, what's a good present for a boy?", "He's six."), ("Hey Lamp, is it going to rain today?", "I want to go for a run."), ("Hey Lamp, look at this.", "Is it straight?"), ("Hey Lamp, I can't sleep.", "Tell me something boring.")]
RIGHT = {"neighbour": ("done", "another"), "goes on": ("middle",), "and more": ("done",)}
KINDS = {"neighbour": NEIGHBOUR, "goes on": GOES_ON, "and more": AND_MORE}


def ways(done, since):
    words = f"{done} {since}"
    told = words + TOLD.replace("{done}", done)
    return [("today", W.TODAY, words, True), ("told", W.TODAY, told, False), ("both", W.TODAY.replace(BEFORE_IT, BEFORE_IT + " " + SENTENCE), told, False)]


def verdict(count):
    out = ["| | asked | today | told | both |", "|---|---:|---:|---:|---:|"]
    for kind in KINDS:
        out.append(f"| {kind}: {' or '.join(RIGHT[kind])} | {count['today', kind][1]} | " + " | ".join(str(count[way, kind][0]) for way in ("today", "told", "both")) + " |")
    if any(count[way, kind][1] < len(some) - 1 for way in ("today", "told", "both") for kind, some in KINDS.items()):
        return out + ["too few answers came back for a verdict"]
    won = lambda way, kind: count[way, kind][0] - count["today", kind][0]
    held = [way for way in ("told", "both") if won(way, "neighbour") >= 5 and won(way, "goes on") >= 0 and won(way, "and more") >= 0]
    return out + [f"HELD by {' and '.join(held)}: {held[0]} is taken" if held else "MISSED"]


def main():
    count, calls, lates = {(way, kind): [0, 0] for way in ("today", "told", "both") for kind in KINDS}, 0, 0
    for kind, some in KINDS.items():
        for n, (done, since) in enumerate(some):
            for way, question, words, closes in ways(done, since):
                try:
                    said = W.ask(question, words, W.OTHERS if n % 2 else W.WITH_IT, calls == 0, closes)
                except urllib.error.HTTPError as error:
                    return print(f"**Refused ({error.code}): no count.**")
                except (OSError, ValueError, KeyError) as error:
                    lates += 1
                    print(f"left out, {way}, {kind}: {type(error).__name__}", flush=True)
                    if lates == 2:
                        return print("**Two in a row had no answer: no count.**")
                    time.sleep(20)
                    continue
                lates, calls = 0, calls + 1
                count[way, kind][0] += said in RIGHT[kind]
                count[way, kind][1] += 1
                if said not in RIGHT[kind]:
                    print(f"{way}, {kind}, {said}: {done} | {since}", flush=True)
    return print("\n" + "\n".join(verdict(count)))


def test():
    assert [len(some) for some in KINDS.values()] == [20, 20, 10] and len({pair for some in KINDS.values() for pair in some}) == 50
    assert W.TODAY.count(BEFORE_IT) == 1
    today, told, both = ways("Hey Lamp, hi.", "And you?")
    assert today[2] == "Hey Lamp, hi. And you?" and told[2] == 'Hey Lamp, hi. And you?"\nAt a pause before this one the words were: "Hey Lamp, hi." You said done. The words behind those were said since.' and SENTENCE in both[1] and both[2] == told[2]
    base = {("today", "neighbour"): 9, ("told", "neighbour"): 14, ("both", "neighbour"): 13, ("today", "goes on"): 18, ("told", "goes on"): 18, ("both", "goes on"): 19, ("today", "and more"): 9, ("told", "and more"): 9, ("both", "and more"): 9}
    ends = lambda **other: verdict({key: [other.get("_".join(key).replace(" ", "_"), some), len(KINDS[key[1]])] for key, some in base.items()})[-1]
    assert ends() == "HELD by told: told is taken" and ends(told_goes_on=17) == ends(told_neighbour=13) == ends(told_and_more=8) == "MISSED" and ends(both_neighbour=15).startswith("HELD by told and both")
    print("ok")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
