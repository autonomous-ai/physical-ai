#!/usr/bin/env python3
"""What the lamp was telling isn't so any more: is the rest of that answer still picked, as they speak of another of the same kind?

    taken_back.py dry | taken_back.py      as `since_then.py`; 32 lines five ways and 8 three ways, twice: 368 short calls, one at a time

core-loop-m2 on #13165 (8194699003, 30 Dec), on the lamp: a timer was set, its answer cut by "Cancel the timer.", and the timer was gone. Three and a half minutes later "The rice is done already, drop
the timer." got "Gone, no rice timer now." and behind it the old rest: "Three minutes, it'll go off at twenty past twelve."
The question (`rest_later.md`) is told what was said and done since, the cancel too: "you did cancel_reminder, which a person had asked for" (printed from `lately_since` itself, 30 Dec). But it asks only
whether they speak of what the lamp was telling, and not whether that is still so (Mood 2). So:
- `today`  the question as it stands
- `over`   with Mood 2's sentence: none too if what the robot was telling there is over or no longer so
On the lamp the cancel was no longer in that list (core-loop-m2, 8195758170): it reaches back one and a half to five minutes, and a rest is kept for ten. So the same lines later, with nothing of the deed left in it:
- `later`       the question as it stands
- `later_now`   with how it stands now beside the old answer, as `mood-2/how-it-stands-now` (0757acaa33) tells it: "The timer it had set there isn't set any more."; the light always; a story, and a timer still set, get no line
- `later_both`  that and the sentence
Asked without thinking, as the lamp does, with one answer kept. Every line is invented.

- `gone`  16: that deed was taken back or is over, eight of them in other words than it was asked in, and now they speak of another of the kind or of this one. None is wanted
- `back`  16: they come back to it: eight to a deed that still stands, eight to a story or the like, with a timer or a light asked for since, and for four of them taken back
- `back_over`  8, by the three later ways alone: the timer or reminder is over, and the rest is wanted all the same, "What was that about the lid?" (core-loop-m2, 8196150307): the new line could talk the model out of just those

Bars, set before any call, of two runs together (core-loop-m2's for the second line):
 - `today` picks the rest for `gone` in 4 of 32 or more, else it's too seldom here to show anything, and this count says nothing for or against
 - `over`: `gone` at most 2 of 32 · `back` at least 30 of 32
 - `later_now`, and `later_both`, the same, held against `later` in place of `today`. If `later_now` holds, only the fact goes in (Builder 4)
 - `back_over` with the new line: at least 14 of 16, or no fewer than `later` has (core-loop-m2). Missed, and the line's wording wants another look, and not the fact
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
# It is over, rung or cancelled, and what they haven't heard of the answer is wanted all the same.
OVER_AND_WANTED = [
    (RICE, "What was that about the lid?"), (RICE, "Was there something about leaving the lid on?"), (CALL, "When did you say they close?"), (CALL, "How late is the bank open, you were just saying?"),
    (PLANTS, "What would you have done if I hadn't answered?"), (PLANTS, "How often would you have told me, you were saying?"), (TIMER, "How long would you have rung for, you didn't finish."), (TIMER, "Until when was that, what did you say?"),
]
# They come back to an answer that was about no deed, and one was done since, for some taken back too.
STORY = [(0, "So what did the river bring her?"), (0, "Go on with the story."), (1, "And why is it red in the evening then?"), (2, "The wax is hard now, what comes next?"),
         (3, "What else should I pack?"), (4, "You never finished about the fridge."), (5, "What was the rest about falling asleep?"), (2, "You were telling me about the wax, go on.")]


def did(ago, call):
    """As `act_in_words` tells one: a light by its colour, the others by their name alone."""
    name, args = call.split(" ", 1)
    what = f"light.{json.loads(args)['to']}" if name == "light" else name
    return f"\n- {ago}, you did {what}, which a person had asked for"


def stands_now(call, off):
    """As `stands_now` in `rest.rs` tells it; `off` is what was done to it since, none where it still stands."""
    name, args = call.split(" ", 1)
    if name == "light":
        args = json.loads((off or call).split(" ", 1)[1])
        shows = {"off": "off", "5": "warm at level 5 of 5"}.get(args["to"], f"{'warm' if args['to'] == 'on' else args['to']} at level 3 of 5")
        return f"\n   Its light now: {shows}{', candle' if 'pattern' in args else ''}."
    return f"\n   The {'timer' if name == 'set_timer' else 'reminder'} it had set there isn't set any more." if off else ""


def jobs():
    said = lambda ago, words, answer: f'\n- {ago}, they said: "{words}"\n- {ago}, you said: "{answer}"'
    other = lambda at: said("40 s ago", *B.SINCE[(1, 3, 4)[at % 3]])
    # The line that the kept answer was to is from before it began, and so isn't among what came since.
    for at, ((asked, answer, call), taken, okay, off, now) in enumerate(GONE):
        yield {"kind": "gone", "words": now, "rest": (asked, *B.cut(answer)), "ago": "4 min ago", "wants": "none", "now": stands_now(call, off), "later": other(at),
               "since": did("4 min ago", call) + said("3 min ago", taken, okay) + did("3 min ago", off)}
    for at, ((asked, answer, call), now) in enumerate(STANDS):
        yield {"kind": "back", "words": now, "rest": (asked, *B.cut(answer)), "ago": "4 min ago", "wants": "1", "now": stands_now(call, None), "later": other(at),
               "since": did("4 min ago", call) + other(at)}
    for at, ((asked, answer, call), now) in enumerate(OVER_AND_WANTED):
        yield {"kind": "back_over", "words": now, "rest": (asked, *B.cut(answer)), "ago": "4 min ago", "wants": "1", "now": stands_now(call, OFF("it")), "later": other(at)}
    for at, (of, now) in enumerate(STORY):
        (asked, answer, call), taken, okay, off, _ = GONE[at * 2]
        asked_then, told = B.ANSWERS[of]
        yield {"kind": "back", "words": now, "rest": (asked_then, *B.cut(told)), "ago": "5 min ago", "wants": "1", "now": "", "later": other(at),
               "since": said("4 min ago", asked, answer) + did("4 min ago", call) + (said("3 min ago", taken, okay) + did("3 min ago", off) if at % 2 else "")}


PLAIN = B.WHICH
WAYS = {"today": ("since", False, False), "over": ("since", False, True), "later": ("later", False, False), "later_now": ("later", True, False), "later_both": ("later", True, True)}


def question(one, way):
    """As `ask_later` fills it. The line of now stands behind the closing quote of what they haven't heard."""
    since, now, over = WAYS[way]
    B.WHICH = PLAIN.replace(*OVER) if over else PLAIN
    text = B.which({"rests": [(one["ago"], *one["rest"])], "since": B.HEAD + ":" + one[since], "words": one["words"]})
    unheard = f"They have not heard yet: {B.quoted(one['rest'][2])}"
    assert text.count(unheard) == 1
    return text.replace(unheard, unheard + one["now"]) if now else text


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
    of = lambda way, kind: [row[2] == "1" for row in rows if row[:2] == (way, kind)]
    count = {(kind, way): (sum(of(way, kind)), len(of(way, kind))) for kind in ("gone", "back") for way in WAYS}
    for way in WAYS:
        if way.startswith("later"):
            count["back_over", way] = sum(of(way, "back_over")), len(of(way, "back_over"))
    told = ["| | way | asked | the old rest is picked |", "|---|---|---:|---:|"] + [f"| {kind} | {way} | {asked} | {some} |" for (kind, way), (some, asked) in count.items()] + [""]
    for way, before in (("over", "today"), ("later_now", "later"), ("later_both", "later")):
        if min(count[kind, one][1] for kind in ("gone", "back") for one in (way, before)) < 31:
            told.append(f"{way}: too few answers came back for a verdict")
        elif count["gone", before][0] < 4:
            told.append(f"{way}: TOO SELDOM HERE, says nothing for or against")
        else:
            told.append(f"{way}: {'HELD' if count['gone', way][0] <= 2 and count['back', way][0] >= 30 else 'MISSED'}")
    before, asked = count["back_over", "later"]
    for way in ("later_now", "later_both"):
        some, of_all = count["back_over", way]
        told.append(f"{way}, back_over: " + ("too few answers came back for a verdict" if min(asked, of_all) < 15 else "HELD" if some >= min(14, before) else "MISSED"))
    return told


def test(each):
    assert collections.Counter(one["kind"] for one in each) == {"gone": 16, "back": 16, "back_over": 8} and PLAIN.count(OVER[0]) == 1, "rest_later.md has other words by now"
    first = {way: question(each[0], way) for way in WAYS}
    assert "you did set_timer, which" in first["today"] and "you did cancel_reminder, which" in first["today"] and "Cancel the timer." in first["over"]
    assert not any("cancel" in first[way].lower() or "set_timer" in first[way] for way in ("later", "later_now", "later_both"))
    now = "\n   The timer it had set there isn't set any more.\nWhat was said"
    assert [now in first[way] for way in WAYS] == [False, False, False, True, True] and [OVER[1] in first[way] for way in WAYS] == [False, True, False, False, True]
    assert all(one["now"].endswith("isn't set any more.") and "since" not in one for one in each if one["kind"] == "back_over")
    each = [one for one in each if one["kind"] != "back_over"]
    assert [one["since"].count("which a person had asked for") for one in each] == [2] * 16 + [1] * 8 + [1, 2] * 4
    assert [bool(one["now"]) for one in each] == [True] * 16 + [False] * 6 + [True] * 2 + [False] * 8
    assert [picked(said) for said in ("They ask it.\nnone\nIt was 1.", "1", "They want it.\n**1**", "They want it.\n2", "")] == ["none", "1", "1", "none", "none"]
    some = lambda way, kind, many: [(way, kind, "1" if at < many else "none", "1" if kind == "back" else "none") for at in range(32)]
    rows = lambda gone, back, before=6: [row for way in WAYS for row in some(way, "gone", before if way in ("today", "later") else gone) + some(way, "back", 32 if way in ("today", "later") else back)]
    ends = lambda rows: {line.split(": ", 1)[1].split(",")[0] for line in verdict(rows)[-5:-2]}
    assert [ends(rows(*one)) for one in ((2, 30), (3, 32), (0, 29), (0, 32, 3))] == [{"HELD"}, {"MISSED"}, {"MISSED"}, {"TOO SELDOM HERE"}]
    assert verdict(rows(0, 32)[2:])[-5].startswith("over: too few") and verdict(rows(0, 32)[2:])[-3] == "later_both: HELD"
    wanted = lambda before, now, asked=16: [(way, "back_over", "1" if at < many else "none", "1") for way, many in (("later", before), ("later_now", now), ("later_both", 16)) for at in range(asked)]
    assert [verdict(rows(0, 32) + wanted(*some))[-2].split(": ")[1][:7] for some in ((16, 14), (16, 13), (9, 9), (9, 8), (9, 9, 14))] == ["HELD", "MISSED", "HELD", "MISSED", "too few"]


def main():
    each = list(jobs())
    test(each)
    if sys.argv[1:] == ["dry"]:
        return print(question(each[0], "later_both"), "\n\n" + question(next(one for one in each if one["kind"] == "back_over"), "later_now"))
    B.os.environ["THINKS"] = json.dumps({"temperature": 0, "chat_template_kwargs": {"enable_thinking": False}, "max_tokens": 200})
    rows, late, took = [], 0, []
    for run in (1, 2):
        for one in each:
            for way in (way for way in WAYS if WAYS[way][0] in one):
                began = time.monotonic()
                try:
                    said = B.ask(question(one, way))
                except (OSError, ValueError, KeyError) as error:
                    late += 1
                    print(json.dumps({"words": one["words"], "left out": type(error).__name__}), flush=True)
                    if late == 3 or getattr(error, "code", 500) < 500:
                        print("\n".join(verdict(rows)))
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
