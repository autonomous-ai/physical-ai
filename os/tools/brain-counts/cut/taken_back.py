#!/usr/bin/env python3
"""What the lamp was telling isn't so any more: is the rest of that answer still picked, as they speak of another of the same kind?

    taken_back.py dry | taken_back.py      as `since_then.py`; 32 lines, two ways, twice: 128 short calls, one at a time

core-loop-m2 on #13165 (8194699003, 30 Dec), on the lamp: a timer was set, its answer cut by "Cancel the timer.", and the timer was gone. Three and a half minutes later "The rice is done already, drop
the timer." got "Gone, no rice timer now." and behind it the old rest: "Three minutes, it'll go off at twenty past twelve."
The question (`rest_later.md`) is told what was said and done since, the cancel too: "you did cancel_reminder, which a person had asked for" (printed from `lately_since` itself, 30 Dec). But it asks only
whether they speak of what the lamp was telling, and not whether that is still so (Mood 2). So:
- `today`  the question as it stands
- `over`   with Mood 2's sentence: none too if what the robot was telling there is over or no longer so
Asked without thinking, as the lamp does, with one answer kept. Every line is invented.

- `gone`  16: that deed was taken back or is over, eight of them in other words than it was asked in, and now they speak of another of the kind or of this one. None is wanted
- `back`  16: they come back to it: eight to a deed that still stands, eight to a story or the like, with a timer or a light asked for since, and for four of them taken back

Bars, set before any call, of two runs together (core-loop-m2's for the second line):
 - `today` picks the rest for `gone` in 4 of 32 or more, else it's too seldom here to show anything, and this count says nothing for or against
 - `over`: `gone` at most 2 of 32 · `back` at least 30 of 32
On our Qwen, so a sign for building and no score."""
import collections
import json
import re
import sys
import time

import since_then as B

OVER = ("None too if you aren't sure:", "None too if what the robot was telling there is over or no longer so, by what has been said and done since. None too if you aren't sure:")
TIMER = ("Set a timer for three minutes.", "Three minutes, it'll go off at twenty past twelve. I'll ring until you say something.", 'set_timer {"seconds":180}')
RICE = ("Can you time the rice, twelve minutes?", "Twelve minutes for the rice, so until quarter to seven. Leave the lid on till then.", 'set_timer {"seconds":720,"text":"rice"}')
CALL = ("Remind me at four to call the bank.", "I'll remind you at four to call the bank. That's in two hours, and they close at five.", 'set_reminder {"text":"call the bank","time":"16:00"}')
PLANTS = ("Remind me tonight to water the plants.", "Tonight at eight, the plants. I'll say it once, and again if you don't answer.", 'set_reminder {"text":"water the plants","time":"20:00"}')
RED = ("Make your light red.", "Red it is, all the way round. It stays like that until you change it or go to bed.", 'light {"to":"red"}')
CANDLE = ("Do the candle light, please.", "Like a candle now, it flickers a little. I'll keep it on for an hour.", 'light {"to":"on","pattern":"candle"}')
OFF = lambda text: f'cancel_reminder {{"text":"{text}"}}'
# The deed, how it was taken back, what the lamp said to that, its call, and what they say now.
GONE = [
    (TIMER, "Cancel the timer.", "It's off.", OFF("timer"), "The rice is done already, drop the timer."),
    (TIMER, "Cancel the timer.", "Okay, no timer.", OFF("timer"), "Set a timer for ten minutes."),
    (TIMER, "Never mind, I don't need it.", "All right, it's gone.", OFF("timer"), "Is there still a timer on?"),
    (RICE, "The rice is done, forget about it.", "Gone. Enjoy it!", OFF("rice"), "Time the eggs for me, six minutes."),
    (RICE, "Stop the rice timer.", "Stopped.", OFF("rice"), "Another timer, for the tea."),
    (RICE, "You don't have to count any more.", "Okay, I've stopped.", OFF("rice"), "How long is left on the timer?"),
    (CALL, "Cancel that reminder.", "Cancelled.", OFF("call the bank"), "Remind me at five to call my sister."),
    (CALL, "I've already talked to them.", "Good, then I won't remind you.", OFF("call the bank"), "What reminders do I have?"),
    (CALL, "Delete the reminder about the bank.", "It's gone.", OFF("call the bank"), "Take all my reminders away."),
    (PLANTS, "Anna's watered them, so leave it.", "Lovely, I'll leave it.", OFF("water the plants"), "Remind me tomorrow to buy soil."),
    (PLANTS, "Cancel the plants reminder.", "Done, no reminder tonight.", OFF("water the plants"), "Do you have a reminder for tonight?"),
    (RED, "Turn the light off.", "Off.", 'light {"to":"off"}', "Make it green."),
    (RED, "That's too much, back to normal.", "Better?", 'light {"to":"white"}', "Can you make the light a bit warmer?"),
    (RED, "Change the light to blue.", "Blue now.", 'light {"to":"blue"}', "What colour is your light?"),
    (CANDLE, "I can't read like this.", "Here, steady and bright.", 'light {"to":"5"}', "Turn your light down a little."),
    (CANDLE, "Light off, please.", "It's off.", 'light {"to":"off"}', "Turn the light on again."),
]
# They come back to a deed that still stands.
STANDS = [
    (TIMER, "Sorry, until when did you say?"), (TIMER, "You were telling me about the timer, go on."), (RICE, "What was that about the lid?"), (RICE, "Where were we with the rice?"),
    (CALL, "What did you say about the bank, when do they close?"), (PLANTS, "And what if I don't answer, you were saying?"), (RED, "How long does the red stay, you didn't finish."), (CANDLE, "What was the rest about the candle light?"),
]
# They come back to an answer that was about no deed, and one was done since, for some taken back too.
STORY = [(0, "So what did the river bring her?"), (0, "Go on with the story."), (1, "And why is it red in the evening then?"), (2, "The wax is hard now, what comes next?"),
         (3, "What else should I pack?"), (4, "You never finished about the fridge."), (5, "What was the rest about falling asleep?"), (2, "You were telling me about the wax, go on.")]


def did(ago, call):
    """As `act_in_words` tells one: a light by its colour, the others by their name alone."""
    name, args = call.split(" ", 1)
    what = f"light.{json.loads(args)['to']}" if name == "light" else name
    return f"\n- {ago}, you did {what}, which a person had asked for"


def jobs():
    said = lambda ago, words, answer: f'\n- {ago}, they said: "{words}"\n- {ago}, you said: "{answer}"'
    # The line that the kept answer was to is from before it began, and so isn't among what came since.
    for (asked, answer, call), taken, okay, off, now in GONE:
        yield {"kind": "gone", "words": now, "rests": [("4 min ago", asked, *B.cut(answer))], "wants": "none",
               "since": B.HEAD + ":" + did("4 min ago", call) + said("3 min ago", taken, okay) + did("3 min ago", off)}
    for at, ((asked, answer, call), now) in enumerate(STANDS):
        between, reply = B.SINCE[(1, 3, 4)[at % 3]]
        yield {"kind": "back", "words": now, "rests": [("4 min ago", asked, *B.cut(answer))], "wants": "1",
               "since": B.HEAD + ":" + did("4 min ago", call) + said("2 min ago", between, reply)}
    for at, (of, now) in enumerate(STORY):
        (asked, answer, call), taken, okay, off, _ = GONE[at * 2]
        asked_then, told = B.ANSWERS[of]
        yield {"kind": "back", "words": now, "rests": [("5 min ago", asked_then, *B.cut(told))], "wants": "1",
               "since": B.HEAD + ":" + said("4 min ago", asked, answer) + did("4 min ago", call) + (said("3 min ago", taken, okay) + did("3 min ago", off) if at % 2 else "")}


def word(said):
    """As `word_behind` in `rest.rs`: the first word of its second line, or the last of all where it wrote one."""
    lines = [line for line in said.strip().split("\n") if re.search(r"\w", line)]
    if not lines:
        return "none"
    words = re.findall(r"\w+", lines[1] if len(lines) > 1 else lines[0])
    return words[0 if len(lines) > 1 else -1].lower()


def picked(said):
    """Only the number of an answer that is kept brings one."""
    return "1" if word(said) == "1" else "none"


def verdict(rows):
    """`rows`: (way, kind, picked, wanted)."""
    of = lambda way, kind: [row for row in rows if row[:2] == (way, kind)]
    told = ["| | way | asked | the old rest is picked |", "|---|---|---:|---:|"]
    count = {(way, kind): (sum(row[2] == "1" for row in of(way, kind)), len(of(way, kind))) for kind in ("gone", "back") for way in ("today", "over")}
    told += [f"| {kind} | {way} | {asked} | {some} |" for (way, kind), (some, asked) in count.items()]
    if min(asked for _, asked in count.values()) < 31:
        return told + ["too few answers came back for a verdict"]
    if count["today", "gone"][0] < 4:
        return told + ["TOO SELDOM HERE: says nothing for or against"]
    return told + ["HELD" if count["over", "gone"][0] <= 2 and count["over", "back"][0] >= 30 else "MISSED"]


def test(each):
    assert collections.Counter(one["kind"] for one in each) == {"gone": 16, "back": 16} and B.WHICH.count(OVER[0]) == 1, "rest_later.md has other words by now"
    first = B.which(each[0])
    assert "you did set_timer, which" in first and "you did cancel_reminder, which" in first and "Cancel the timer." in first
    assert sum("cancel_reminder" in one["since"] for one in each if one["kind"] == "back") + sum("light.white" in one["since"] or "light.blue" in one["since"] or "light.off" in one["since"] for one in each if one["kind"] == "back") == 4
    assert [picked(said) for said in ("They ask it.\nnone\nIt was 1.", "1", "They want it.\n**1**", "They want it.\n2", "")] == ["none", "1", "1", "none", "none"]
    rows = lambda gone, right: [("today", "gone", "1", "none")] * 6 + [("today", "gone", "none", "none")] * 26 + [("today", "back", "1", "1")] * 32 + [
        ("over", "gone", "1" if at < gone else "none", "none") for at in range(32)] + [("over", "back", "1" if at < right else "none", "1") for at in range(32)]
    assert [verdict(rows(*some))[-1] for some in ((2, 30), (3, 32), (0, 29))] == ["HELD", "MISSED", "MISSED"]
    assert verdict(rows(0, 32)[4:])[-1].startswith("too few") and verdict([(w, k, "none" if (w, k) == ("today", "gone") else p, r) for w, k, p, r in rows(0, 32)])[-1].startswith("TOO SELDOM")
    return first


def main():
    each = list(jobs())
    first = test(each)
    ways = {"today": B.WHICH, "over": B.WHICH.replace(*OVER)}
    if sys.argv[1:] == ["dry"]:
        B.WHICH = ways["over"]
        return print("\n\n".join(B.which(each[at]) for at in (0, 25)))
    B.os.environ["THINKS"] = json.dumps({"temperature": 0, "chat_template_kwargs": {"enable_thinking": False}, "max_tokens": 200})
    rows, late, took = [], 0, []
    for run in (1, 2):
        for one in each:
            for way, B.WHICH in ways.items():
                began = time.monotonic()
                try:
                    said = B.ask(B.which(one))
                except (OSError, ValueError, KeyError) as error:
                    late += 1
                    print(json.dumps({"words": one["words"], "left out": type(error).__name__}), flush=True)
                    if late == 3 or getattr(error, "code", 500) < 500:
                        sys.exit("ENDED")
                    continue
                took.append(time.monotonic() - began)
                rows.append((way, one["kind"], picked(said), one["wants"]))
                if picked(said) != one["wants"]:
                    print(json.dumps({"run": run, "way": way, "kind": one["kind"], "words": one["words"], "picked": picked(said), "said": said[:140]}, ensure_ascii=False), flush=True)
    print("\n" + "\n".join(verdict(rows)))
    took.sort()
    print(f"\n{took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten", B.USED)


if __name__ == "__main__":
    main()
