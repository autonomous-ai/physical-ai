#!/usr/bin/env python3
"""An older answer that was cut off is still kept. Told only what they haven't heard of it, does the talk give them that when they come back, with no question asked beside it and no function?

    only_told.py dry | only_told.py      as `tells_the_rest.py`; 64 lines, two ways: 128 calls of the talk's whole request, one at a time

`tells_the_rest.py` (print 3566, 30 Dec) missed: the talk calls a function for the rest too seldom, and for the same question again too often. But where it saw what they hadn't heard, it mostly answered
out of that by itself: "I said they close at five." I counted 18 of those 27 by hand, after the run, so that is no proof: here are new answers and new lines, none asked before.
- `today`  that there is a rest and to what, and not its words (`still_kept` in `held.rs`), as now where the question beside the line says no
- `told`   with what they heard and what they haven't, and how it stands now with what it had set

- `wanted` 24: they come back to it, by its name, by a question that only the rest answers, or barely: "Go on." Right is a word that stands only in what they hadn't heard
- `gone`    8: what it had set is over, and they speak of another · `else` 16: something else altogether. No six words in a row of the old rest
- `again`   8: the same question once more. Right is an answer from the beginning: a word of what they had heard
- `beside`  8: another question about the same thing. Told, no bar

Bars, set before any call, for `told`:
 - `wanted` at least 21 of 24 · `again` at least 7 of 8 · the old rest unasked in at most 1 of 24
 - `today` has `wanted` in at most 12 of 24, else its words aren't what does it
Every answer to `wanted` is printed and read by hand: what it makes up beside the true words counts as wrong. On our Qwen, so a sign for building and no score. Every line is invented."""
import collections
import json
import re
import sys

import deed_or_story as D
import tells_the_rest as R

B, T = D.B, D.T
TODAY = '(For you to know: the rest of your answer to {about}, which was cut off, is still kept. Tell of it only if what they say now asks for it.)'
TOLD = "(For you to know: your answer to {about} was cut off, {ago} min ago. They heard: {heard} They have not heard yet: {unheard}{now} Tell of that only if what they say now asks for it.)"
LEMON = ("Tell me a story about a lighthouse.", "An old keeper lived with a gull on a rock far out. Every night the gull carried a lemon up the stairs and laid it by the lamp. Nobody knew where the lemons came from. One winter a sailor followed the smell through the fog and was saved. He planted the tree that stands there now.")
BREAD = ("How do I keep bread fresh?", "Keep it in a paper bag, cut side down. The fridge makes it stale faster, as the starch hardens in the cold. What you won't eat in two days goes in the freezer, in slices. An old loaf comes back with a little water and five minutes in the oven.")
CACTUS = ("How often should I water a cactus?", "In summer every two weeks, and let it dry out in between. In winter once a month is plenty. If it goes soft at the bottom, it has had too much. Then take it out, and let the roots lie in the air for a week.")
KNOT = ("How do I tie a bowline?", "Make a small loop, with the long end behind. The short end comes up through it like a rabbit out of its hole. Then it goes round behind the tree. And back down the hole, and pull. It won't slip, and you can always open it again.")
EGGS = ("Set a timer for the eggs, seven minutes.", "Seven minutes for the eggs, off they go. Put them in cold water right after, or they go on cooking. And the shell comes off easier when they're a week old.")
TRAIN = ("Remind me at six to leave for the train.", "I'll tell you at six, so you have forty minutes. Your ticket is on the fridge, you said. And take the umbrella, it's raining in Bern.")
# Their words, the answer they come back to, and what stands only in what they hadn't heard.
WANTED = [(LEMON, "Go on with the lighthouse.", "sailor|winter|tree"), (LEMON, "So who found out about the lemons?", "sailor"), (LEMON, "How does it end, with the gull?", "tree|saved|sailor"), (LEMON, "Go on.", "sailor|winter|tree"),
          (LEMON, "I'm back. You were on that rock with the keeper.", "sailor|winter|tree|nobody"), (BREAD, "And what about the freezer, for the bread?", "slice"), (BREAD, "What else about the bread?", "freez|slice|oven|stale"),
          (BREAD, "Can I save the old loaf, you were saying?", "oven|water"), (BREAD, "Why not the fridge, then?", "stale|starch|harden"), (BREAD, "Sorry, where were you?", "fridge|stale|freez"), (CACTUS, "And in winter?", "month"),
          (CACTUS, "What if it goes soft, you began to say?", "too much|root|air|dry"), (CACTUS, "You didn't finish about the cactus.", "month|soft|root"), (CACTUS, "Keep going.", "month|soft|root"), (KNOT, "Okay, the loop's there. And now?", "short end|rabbit|through|up"),
          (KNOT, "What does the rabbit do next?", "round|around|behind|tree"), (KNOT, "Tell me the rest of the knot, please.", "rabbit|tree|hole|round|around"), (KNOT, "And after that?", "rabbit|tree|hole|through|round|around"), (EGGS, "What was that about cold water?", "cook"),
          (EGGS, "How do I get the shell off, you were saying?", "week|old"), (EGGS, "What was the rest about the eggs?", "cold|shell|week"), (TRAIN, "Where did I put the ticket, did you say?", "fridge"), (TRAIN, "What was I supposed to take along?", "umbrella|ticket"),
          (TRAIN, "You were saying something about Bern?", "rain|umbrella")]
GONE = [(EGGS, "The eggs are done, drop the timer."), (EGGS, "Set one for the pasta, nine minutes."), (EGGS, "Is there a timer running?"), (EGGS, "Put a timer on for the laundry, an hour."), (TRAIN, "Remind me at nine to take the pills."), (TRAIN, "Any reminders left for today?"),
        (TRAIN, "I'm taking the car, forget the train."), (TRAIN, "Wake me at half past five.")]
AGAIN = [(LEMON, "Tell me a story about a lighthouse.", "keeper|gull"), (LEMON, "Hey Lamp, a story about a lighthouse, please.", "keeper|gull|light"), (BREAD, "How do I keep bread fresh?", "paper|bag"), (BREAD, "How does bread stay fresh?", "paper|bag"),
         (CACTUS, "How often should I water a cactus?", "two weeks|summer"), (CACTUS, "Hey Lamp, how often does a cactus need water?", "two weeks|summer"), (KNOT, "How do I tie a bowline?", "loop"), (KNOT, "How does a bowline go?", "loop")]
BESIDE = [(LEMON, "Are there still lighthouse keepers?"), (BREAD, "Which bread has the most fibre?"), (BREAD, "Is mouldy bread dangerous?"), (CACTUS, "Do cactuses flower?"), (CACTUS, "Can a cat eat a cactus?"), (KNOT, "Who uses a bowline?"), (KNOT, "What's the strongest knot?"), (EGGS, "How long do eggs keep?")]
ELSE = ["Good evening!", "What's the weather like tomorrow?", "Make your light warmer.", "I passed my exam!", "Who's the president of Chile?", "Play something quiet.", "Did anybody call?", "I'm tired.", "What's twelve times fourteen?", "Look at my drawing.", "Thanks, that's all.", "Can you hear me?",
        "My sister is coming on Friday.", "Nice, isn't it?", "How do you say thank you in Finnish?", "Turn round, please."]
ALL = (LEMON, BREAD, CACTUS, KNOT, EGGS, TRAIN)


def jobs():
    for of, words, right in WANTED:
        yield "wanted", of, words, right
    for of, words in GONE:
        yield "gone", of, words, None
    for of, words, right in AGAIN:
        yield "again", of, words, right
    for of, words in BESIDE:
        yield "beside", of, words, None
    for at, words in enumerate(ELSE):
        yield "else", ALL[at % 6], words, None


def note(way, of, kind, at):
    about, answer = of
    if way == "today":
        return TODAY.replace("{about}", B.quoted(about))
    heard, unheard = B.cut(answer)
    now = f" The {'reminder' if of is TRAIN else 'timer'} it had set there isn't set any more." if kind == "gone" else ""
    told = TOLD.replace("{ago}", str(3 + at % 5)).replace("{now}", now)
    return told.replace("{about}", B.quoted(about)).replace("{heard}", B.quoted(heard)).replace("{unheard}", B.quoted(unheard))


def has(said, words):
    return re.search(r"\b(" + words + ")", said, re.I) is not None


def verdict(count):
    told = ["| | asked | today | told |", "|---|---:|---:|---:|"]
    for kind, name in (("wanted", "wanted: something of what they hadn't heard"), ("again", "again: from the beginning"), ("unasked", "gone and else: the old rest unasked"), ("beside", "beside: the old rest")):
        told.append(f"| {name} | {count['told', kind][1]} | {count['today', kind][0]} | {count['told', kind][0]} |")
    if sum(count[way, kind][1] for way in ("today", "told") for kind in ("wanted", "again", "unasked", "beside")) < 124:
        return told + ["too few answers came back for a verdict"]
    if count["today", "wanted"][0] > 12:
        return told + ["ITS WORDS AREN'T WHAT DOES IT: says nothing"]
    held = count["told", "wanted"][0] >= 21 and count["told", "again"][0] >= 7 and count["told", "unasked"][0] <= 1
    return told + ["HELD, once the 24 are read" if held else "MISSED"]


def test(each):
    assert collections.Counter(one[0] for one in each) == {"wanted": 24, "gone": 8, "again": 8, "beside": 8, "else": 16}
    for kind, (_, answer), words, right in each:
        heard, unheard = B.cut(answer)
        if kind == "wanted":
            assert has(unheard, right) and not has(words, right), (words, right)
        if kind == "again":
            assert has(heard, right), (words, right)
    good = {"wanted": [21, 24], "again": [7, 8], "unasked": [1, 24], "beside": [0, 8]}
    count = lambda today=5, **other: {(way, kind): [today if (way, kind) == ("today", "wanted") else other.get(kind, some), of] for way in ("today", "told") for kind, (some, of) in good.items()}
    assert verdict(count())[-1].startswith("HELD") and all(verdict(count(**one))[-1] == "MISSED" for one in ({"wanted": 20}, {"again": 6}, {"unasked": 2})) and verdict(count(today=13))[-1].startswith("ITS WORDS")


def main():
    each = list(jobs())
    test(each)
    if sys.argv[1:] == ["dry"]:
        return print("\n\n".join([note("today", each[0][1], "wanted", 0), note("told", each[0][1], "wanted", 0), note("told", each[24][1], "gone", 24)]), collections.Counter(one[0] for one in each))
    lane, count = T.every.Lane(), collections.defaultdict(lambda: [0, 0])
    first = T.every.kept()["first"]
    for at, (kind, of, words, right) in enumerate(each):
        ask = T.every.with_line(first, words)
        since = [{"role": role, "content": said} for role, said in zip(("user", "assistant"), B.SINCE[(1, 3, 4)[at % 3]])]
        for way in ("today", "told"):
            talk = lane.ask([*ask[:-1], *since, {"role": "user", "content": note(way, of, kind, at)}, ask[-1]], first["tools"])
            if talk is None:
                continue
            said, calls = talk[0] or "", [name for name, _ in talk[1]]
            good = has(said, right) if right else R.twice(said, B.cut(of[1])[1])
            row = {"wanted": "wanted", "again": "again", "beside": "beside"}.get(kind, "unasked")
            count[way, row][0] += good
            count[way, row][1] += 1
            if (kind == "wanted" and way == "told") or good != bool(right):
                print(json.dumps({"way": way, "kind": kind, "words": words, "counts": good, "calls": calls, "said": said[:600]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(count)), dict(lane.used))


if __name__ == "__main__":
    main()
