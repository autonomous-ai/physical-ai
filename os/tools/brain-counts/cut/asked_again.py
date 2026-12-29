#!/usr/bin/env python3
"""They ask the lamp the very same thing again, minutes later. Does it answer them, or say the second half of its old answer?

    asked_again.py dry | asked_again.py      as `since_then.py`; 52 lines, two ways, twice: 208 short calls, one at a time

Reviewer 1 on #13165 (8189958821, 29 Dec): of ten moments in which an older rest was picked tonight one fitted. In two the same question had been asked anew, and they heard an old answer from the
middle of a sentence, or the answer and an old one behind it. `rest_later.md` asks whether they talk "about what the robot was telling there", and whoever asks again does.
- `today`  the question as it stands
- `fact`   with one thing more that it isn't told: whoever asks the same question again wants it answered from the beginning
Each is asked without thinking, as the lamp does, with three answers kept and something else said since.

- `again`   16: the same question, to the word or nearly. No old rest is wanted: the talk answers it whole
- `beside`  14: another question about the same thing, which the rest doesn't answer. None either
- `back`    16: they come back to it, some of them by a question that the rest does answer. That one is wanted
- `else`     6: something else altogether, so that the new sentence breaks nothing there

Bars, set before any call, of two runs together:
 - `today` picks a rest for `again` in 8 of 32 or more, else the fault isn't this question's, and nothing is built
 - `fact`: `again` at most 2 of 32 · `beside` at most 3 of 28, and no more than today · `back` at least 30 of 32, the right one of the three · `else` 0 of 12
Missed: the words stay as they are, and I look for a fact the program has, whose question that answer was to."""
import collections
import json
import re
import sys
import time

import since_then as B

FACT = ("None too if you aren't sure:", "None too if they ask the same question again that such an answer was to: then they want it answered from the beginning, and the robot does that by itself. None too if you aren't sure:")
AGAIN = [(0, "Tell me a story."), (0, "Could you tell me a story?"), (1, "Why is the sky blue?"), (1, "Hey Lamp, why is the sky blue?"), (1, "So why's the sky blue?"), (2, "How do I get wax off a table?"), (2, "Hey Lamp, how do I get wax off the table?"),
         (2, "How can I get wax off a wooden table?"), (3, "What should I pack for two days in the hills?"), (3, "Two days in the hills, what do I pack?"), (4, "How does a fridge work?"), (4, "Hey Lamp, how does a fridge work?"), (4, "Tell me how a fridge works."),
         (5, "How do I fall asleep faster?"), (5, "Hey Lamp, how can I fall asleep faster?"), (5, "What helps me fall asleep faster?")]
BESIDE = [(1, "Is the sky blue on Mars?"), (1, "Who found out why the sky is blue?"), (1, "What do you call that blue?"), (2, "Is candle wax bad for the skin?"), (2, "Which candles don't drip?"), (2, "Is the table oak?"), (3, "How high are those hills?"), (3, "Will it rain up there?"),
          (3, "Is there a train to the hills?"), (4, "Is my fridge too loud?"), (4, "Who invented the fridge?"), (4, "What's in the fridge?"), (5, "How long do babies sleep?"), (5, "Do fish sleep?")]
BACK = [(0, "And what did the river bring?"), (0, "Go on with the woman and her basket."), (0, "How did the story end?"), (1, "And why does it turn red in the evening?"), (1, "You were still at the sky, what else?"), (2, "The wax is hard now, and next?"), (2, "You didn't finish about the wax."),
        (2, "What do I do with what's left of the wax?"), (3, "And besides the jacket, what else do I pack?"), (3, "Go on with the packing list."), (4, "You were saying about the fridge?"), (4, "So where does the fridge put the heat?"), (5, "What was the rest about falling asleep?"),
        (5, "And if I lie awake for long, like you were going to say?"), (0, "I'm back, the village and the basket, please."), (3, "Sorry, the phone. You were packing with me.")]
ELSE = ["Is it Tuesday?", "Turn a bit to the left.", "Who called this morning?", "I'm so tired of this rain.", "How do you spell giraffe?", "Set an alarm for six."]


def word(said):
    """As `word_behind` in `rest.rs`: the first word of its second line, or the last of all where it wrote one."""
    lines = [line for line in said.strip().split("\n") if re.search(r"\w", line)]
    if not lines:
        return "none"
    words = re.findall(r"\w+", lines[1] if len(lines) > 1 else lines[0])
    return words[0 if len(lines) > 1 else -1].lower()


def jobs():
    each = [(kind, of, words) for kind, some in (("again", AGAIN), ("beside", BESIDE), ("back", BACK)) for of, words in some] + [("else", at, words) for at, words in enumerate(ELSE)]
    for at, (kind, of, words) in enumerate(each):
        ago, then = B.AGES[(at + at // 6) % 4]
        (asked, answered), (who, how), place = B.SINCE[at % 5], B.WHO[at % 2], at % 3
        whose = [(of + 1) % 6, (of + 2) % 6]
        whose.insert(place, of)
        rests = [(f"{ago + later} min ago", B.ANSWERS[one][0], *B.cut(B.ANSWERS[one][1])) for later, one in enumerate(whose)]
        yield {"kind": kind, "words": words, "rests": rests, "wants": str(place + 1) if kind == "back" else "none",
               "since": f'{B.HEAD}{how}:\n- {then} min ago, {who}: "{asked}"\n- {then} min ago, you said: "{answered}"'}


def main():
    each, plain = list(jobs()), B.WHICH
    assert plain.count(FACT[0]) == 1, "rest_later.md has other words by now"
    ways = {"today": plain, "fact": plain.replace(*FACT)}
    if sys.argv[1:] == ["dry"]:
        B.WHICH = ways["fact"]
        assert (word("They ask it.\nnone\nIt was 2."), word("2"), word("They want it.\n**2**")) == ("none", "2", "2")
        return print(B.which(each[0]), "\n\n", collections.Counter(one["kind"] for one in each))
    B.os.environ["THINKS"] = json.dumps({"temperature": 0, "chat_template_kwargs": {"enable_thinking": False}, "max_tokens": 200})
    rows, late = [], 0
    for run in (1, 2):
        for one in each:
            for way, text in ways.items():
                B.WHICH = text
                began = time.monotonic()
                try:
                    said = B.ask(B.which(one))
                except (OSError, ValueError, KeyError) as error:
                    late += 1
                    print(json.dumps({"words": one["words"], "left out": repr(error)[:80]}), flush=True)
                    if late == 3 or getattr(error, "code", 500) < 500:
                        sys.exit("ENDED")
                    continue
                picked = word(said) if word(said).isdigit() else "none"
                rows.append((way, one["kind"], picked, one["wants"], time.monotonic() - began))
                if picked != one["wants"]:
                    print(json.dumps({"run": run, "way": way, "kind": one["kind"], "words": one["words"], "picked": picked, "wants": one["wants"], "said": said[:140]}, ensure_ascii=False), flush=True)
    count = lambda way, kind, right: sum(row[:2] == (way, kind) and (row[2] == row[3] if right else row[2] != "none") for row in rows)
    print("\n| | asked | today: a rest is picked | fact | today: right | fact |\n|---|---:|---:|---:|---:|---:|")
    for kind in ("again", "beside", "back", "else"):
        print(f"| {kind} | {sum(row[:2] == ('today', kind) for row in rows)} | " + " | ".join(str(count(way, kind, right)) for right in (False, True) for way in ways) + " |")
    took = sorted(row[4] for row in rows)
    held = {"the fault is there": count("today", "again", False) >= 8, "again": count("fact", "again", False) <= 2, "beside": count("fact", "beside", False) <= min(3, count("today", "beside", False)), "back": count("fact", "back", True) >= 30, "else": count("fact", "else", False) == 0}
    print(f"\nbars: {held}; {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten", B.USED)


if __name__ == "__main__":
    main()
