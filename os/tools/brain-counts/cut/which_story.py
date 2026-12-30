#!/usr/bin/env python3
"""Two answers were cut: the first with a "wait", the second only spoken over. Which of them do they want the end of?

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B which_story.py

`mind/src/rest_later.md` lists what they told to wait, here the first alone. On the lamp (30 Dec, 17:12) "I still want to hear the end
about the gardener" got the gardener, and the dragon's end behind it: that the gardener had been told at all stood nowhere in the question.
Now it stands in what was said since. Twenty lines want the second (none is right, as the talk tells that one by itself), twenty the first
(its number is right). Ten more name neither, right behind the second; a person would mean that one, and they have no bar (Builder 4).
Each is asked as it is `now` and as it `was`, one at a time: 100 short calls.
**Bars, of the way it is now: none for 19 of the 20, the number for 19 of the 20.** `was` only shows whether these lines are the hard ones.
Fewer than 19 answered of a kind: no verdict. Every line is made up, and every answer is printed. TEST=1 calls nothing.
"""

import json
import os
import re
import sys
import time

from since_then import HEAD, USED, WHO, ask, quoted, which

# What they had asked, what they heard of it, and what not. The two of a pair are told one after the other.
PAIRS = [
    (("Tell me a story about a dragon.", "In a garden behind the hill a dragon slept under the plum tree.", "One morning a girl knocked at his cave. He woke, and asked her in for tea."),
     ("Now one about a gardener.", "A gardener dug in her beds from morning to night.", "Under the last rose lay a key. It opened the old gate, and behind it was the sea."),
     ("I still want to hear the end about the gardener.", "So what did she find in her beds?"),
     ("I still want to hear the end about the dragon.", "What happened to the dragon under the plum tree?")),
    (("Why is the sky blue?", "Sunlight has every colour in it, and the air scatters the blue far more than the red.", "In the evening the light has a longer way, and mostly red is left."),
     ("And how does a fridge work?", "It doesn't make cold, it carries heat out.", "At the back it gives the heat off again, so it's warm there."),
     ("Go on about the fridge, please.", "You hadn't finished with the fridge."),
     ("Go on about the sky, please.", "You hadn't finished with the sky.")),
    (("How do I get wax off a table?", "Let it go hard first, or put some ice on it.", "Then lift it off with a plastic card, and take the rest with a warm cloth."),
     ("What should I pack for two days in the hills?", "A warm layer, a rain jacket and shoes that have seen a hill before.", "Water, something salty and a small torch."),
     ("What else goes in the bag?", "And after the shoes, what else do I take?"),
     ("The wax is hard now. What comes next?", "Back to the table. How do I get it off?")),
    (("Tell me about the first people on the moon.", "Two of them went down in a small ship, and the third stayed above.", "They had seconds of fuel left when they landed."),
     ("Who built the first bicycle?", "A man in Mannheim built a wooden one that you pushed along with your feet.", "The pedals came some forty years later, in Paris."),
     ("And when did the bicycle get its pedals?", "Sorry, go on with the bicycle."),
     ("And how did the landing on the moon go?", "Sorry, go on with the moon.")),
    (("How do I make pancakes?", "Mix flour, milk and two eggs, and let it stand for a while.", "Then a hot pan, a little butter, and turn them once."),
     ("Tell me something about whales.", "The blue whale is the largest animal there has ever been.", "Its heart alone weighs as much as a small car."),
     ("What more is there about whales?", "Tell me the rest about that whale."),
     ("The batter has stood long enough, what now?", "Tell me the rest about the pancakes.")),
]
# Nothing is named, only which of the two: said of every pair.
THAT = ["Sorry. I want the end of that last one.", "Go on with the second one, the one you've just been telling."]
FIRST = ["And now the end of the first one, the one I told you to wait with.", "Go back to the first one and tell me how it goes on."]
NEITHER = ["I want to hear the end.", "Sorry, go on.", "And how does it go on?", "Okay, tell me the rest.", "Where were we?"]
BETWEEN = [("What time is it?", "Ten past four."), ("Is it cold outside?", "Eight degrees, so take a jacket.")]
WANTED = 19


def lines():
    for at, (first, second, of_second, of_first) in enumerate(PAIRS):
        for n in range(4):
            asks = [("none", [*of_second, *THAT][n]), ("1", [*of_first, *FIRST][n])]
            for wants, words in asks + ([("neither", NEITHER[(at + n * 2) % 5])] if n < 2 else []):
                (asked, answered), (who, how) = BETWEEN[(at + n) % 2], WHO[n % 2]
                told = [f'- 3 min ago, {who}: "{second[0]}"',
                        f'- 3 min ago, you said: "{second[1]}" (cut short, and they did not hear: "{second[2]}")',
                        f'- 2 min ago, {who}: "{asked}"', f'- 2 min ago, you said: "{answered}"']
                for way in ("now", "was"):
                    since = "\n".join([f"{HEAD}{how}:"] + [one for one in told if way == "now" or second[1] not in one])
                    yield {"way": way, "wants": wants, "words": words, "since": since, "rests": [("5 min ago", *first)]}


def answer_of(said):
    """The one word, as the mind reads it: on the line behind what it says first, or the last word if all is in one line."""
    told = [words for line in said.lower().splitlines() if (words := re.findall(r"[^\W_]+", line))]
    word = "" if not told else told[1][0] if len(told) > 1 else told[0][-1]
    return "1" if word == "1" else word if word == "none" else "unclear"


def verdict(rows):
    out = ["| | asked | right | as it was |", "|---|---:|---:|---:|"]
    held, sums = [], []
    for wants, name in (("none", "they want the second"), ("1", "they want the first")):
        now, was = ([row for row in rows if row["way"] == way and row["wants"] == wants] for way in ("now", "was"))
        right = [sum(row["answer"] == wants for row in some) for some in (now, was)]
        out.append(f"| {name} | {len(now)} | {right[0]} | {right[1]} of {len(was)} |")
        held.append(None if right[0] < WANTED <= right[0] + 20 - len(now) or len(now) < WANTED else right[0] >= WANTED)
    for way in ("now", "was"):
        some = [row["answer"] for row in rows if row["way"] == way and row["wants"] == "neither"]
        sums.append(f"{way}: none {some.count('none')}, the first {some.count('1')}, unclear {some.count('unclear')}, of {len(some)}")
    word = "MISSED" if False in held else "no verdict, too few answered" if None in held else "HELD"
    return "\n".join([*out, "", "Neither named, no bar: " + " · ".join(sums), "", f"**{word}** (bar: {WANTED} of 20 in both)"])


def test():
    asked = list(lines())
    count = {(way, wants): sum(one["way"] == way and one["wants"] == wants for one in asked) for way in ("now", "was") for wants in ("none", "1", "neither")}
    assert list(count.values()) == [20, 20, 10] * 2, count
    for one in asked:
        text = which(one)
        assert "{" not in text and one["words"].replace('"', "'") in text
        second = next(two for first, two, *_ in PAIRS if first[0] == one["rests"][0][1])
        assert (second[1] in text) == (one["way"] == "now") and second[0] in text
        assert text.count(one["rests"][0][2]) == 1
    assert [answer_of(said) for said in ("They mean it.\n1", "Whales.\nnone.", "none", "", "Dragon\n2")] == ["1", "none", "none", "unclear", "unclear"]
    right = [{**one, "answer": one["wants"].replace("neither", "none")} for one in asked]
    assert "**HELD**" in verdict(right)
    wrong = [dict(row) for row in right]
    for row in [row for row in wrong if row["way"] == "now" and row["wants"] == "none"][:2]:
        row["answer"] = "1"
    assert "**MISSED**" in verdict(wrong)
    assert "no verdict" in verdict([row for at, row in enumerate(right) if at > 15])
    print("the script's own test: fine")


def main():
    rows, lates = [], 0
    for one in lines():
        began = time.monotonic()
        row = {key: one[key] for key in ("way", "wants", "words")}
        try:
            said = ask(which(one))
        except (OSError, ValueError, KeyError) as error:
            lates += 1
            print(json.dumps({**row, "left out": type(error).__name__}), flush=True)
            if lates == 2 or getattr(error, "code", None):
                print("\n**Ended early: refused, or two in a row without an answer.**")
                break
            continue
        lates = 0
        row.update(answer=answer_of(said), said=" / ".join(said.split("\n")), took=round(time.monotonic() - began, 1))
        rows.append(row)
        print(json.dumps(row, ensure_ascii=False), flush=True)
    print("\n" + verdict(rows) + f"\n\nUsed: {USED['calls']} calls, {USED['in']} tokens in, {USED['out']} out.")


if __name__ == "__main__":
    test()
    if not os.environ.get("TEST"):
        sys.exit(main())
