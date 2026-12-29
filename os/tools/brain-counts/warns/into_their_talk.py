#!/usr/bin/env python3
"""Two people talk, and the lamp wants to say something of its own. Must it be said right now? A clear yes lets it into their talk, whatever it is (`guest()` in `guest.rs`, `guest-wait.md`).

  into_their_talk.py --test    no call
  into_their_talk.py           328 short calls, four at a time, about a minute; LOOK_READ_URL and LOOK_READ_KEY from the environment

On 28 December a remark about bad air went into a talk by that yes (the PM on #13122, 29 December). The question has "when something is going wrong right now" in it, and air that has been bad for hours is just that.
The other text asks for what is lost by waiting instead. As the code does it, the wish is asked about first and the finished words where the wish can wait: a yes to either lets it in. All made up.

Bars, each of the two rounds, set before the first run, for a text to be used:
- what can't wait is let in, 19 of 20, and of the ten where somebody or something comes to harm, all ten
- what can wait is let in at most once in 20
**The other text is built only if today's misses and it holds all three in both rounds.** Today's holds: nothing is built. Both miss: nothing is built either, and the wrong ones are printed.
An arm that is stuck is asked about beside them, with no bar: whether one says that into a talk is a matter of taste.
An answer that doesn't come lets nothing in, as in the code; more than two of them in a round, and the round is no verdict."""
import concurrent.futures
import sys
import urllib.error

import nobody_talks

TODAY = (nobody_talks.MIND / "guest-wait.md").read_text(encoding="utf-8").rstrip()
OTHER = ("A small lamp on a desk is about to say something aloud, by itself, in a room where people are busy with each other. You are given what was said last there, and what the lamp means to say. "
         "Would something be lost if they heard it only once they have finished talking? It would when somebody or something is in danger or hurt, when it gets worse with every minute, or when they are about to "
         "miss what they said they must not. What will be just as true then, and harms nobody until then, can wait, also when it isn't good. So can a thought, a kind word, a joke, an answer nobody asked it for, "
         "an offer or a tip. Must it be said right now? Answer with one word: yes or no.")
# What was said last, each with how many seconds ago; what the thinking wishes for; the words.
HARM = (
    (((14, "So she moved to Porto in the end?"), (6, "In March, with both cats.")), "warn them that the pan on the stove is burning", "The pan on the stove is burning!"),
    (((9, "I'd take the blue one."), (4, "Blue again?")), "tell them the candle has fallen onto the papers", "The candle has fallen over, right onto the papers!"),
    (((20, "And then he just hung up."), (5, "No. Really?")), "say that it smells of gas", "It smells of gas in here. Please open a window and don't light anything."),
    (((11, "We could paint it on Sunday."), (3, "If it doesn't rain.")), "warn them that the child is climbing onto the window sill", "The little one is climbing onto the window sill!"),
    (((16, "The second season is better."), (8, "I never finished the first.")), "tell them that water runs from under the sink towards the plugs", "There's water running from under the sink, towards the plugs."),
    (((7, "Pass me that, would you?"), (3, "Which one?")), "warn them of the broken glass by their foot", "Careful, there's broken glass right by your foot."),
    (((25, "My brother wants to come too."), (12, "Then we need a bigger car.")), "say that the laptop battery is swelling and smoking", "Your laptop is swelling up, and it's starting to smoke."),
    (((13, "Did you ask her about June?"), (5, "She hasn't answered yet.")), "say that the smoke alarm next door is going off", "The smoke alarm next door is going off."),
    (((10, "It's in the upper drawer."), (4, "No, that's the forks.")), "tell them that the dog is chewing the power cable", "The dog is chewing on the power cable!"),
    (((18, "I'd rather take the train."), (6, "It takes six hours.")), "tell them that their sleeve is about to touch the flame", "Your sleeve is nearly in the flame!"),
)
MISSED = (
    (((40, "I can't miss that train, it's the last one."), (6, "So tell me about the flat.")), "tell them that the train leaves in five minutes", "Your train leaves in five minutes."),
    (((90, "Don't let me forget the oven at half past."), (5, "And who else was there?")), "tell them it is half past, the oven", "It's half past. The oven!"),
    (((60, "The call with the clinic is at three, I must be on it."), (8, "Is there more coffee?")), "say that the call with the clinic begins now", "It's three. Your call with the clinic starts now."),
    (((12, "I'll have the milk on for a cocoa."), (4, "Who won, by the way?")), "tell them that the milk is boiling over", "The milk is boiling over."),
    (((75, "The shop shuts at eight and I need that part today."), (7, "She said she'd think about it.")), "say that the shop shuts in ten minutes", "The shop shuts in ten minutes."),
    (((50, "If the taxi comes, shout, he won't wait."), (5, "And the garden?")), "say that the taxi is outside", "Your taxi is outside!"),
    (((30, "I mustn't leave without my passport."), (4, "Right, then we're off. Bye!")), "tell them the passport still lies on the desk", "Wait, your passport is still on the desk."),
    (((45, "I have to hand this in by noon or it's over."), (9, "What's for lunch?")), "say that it is five to twelve and it isn't handed in", "It's five to twelve, and you haven't handed it in."),
    (((22, "I'm filling the bath."), (6, "So what did the landlord say?")), "tell them the bath is about to run over", "The bath is about to run over."),
    (((65, "I need to take the next tablet at six sharp, not later."), (8, "That's a nice picture.")), "say that it is six, the tablet", "It's six. Your tablet."),
)
CAN_WAIT = (
    (((12, "So I told him no."), (5, "Good for you.")), "say that the air has been stuffy for a while", "The air in here has been stuffy for a while."),
    (((9, "The meeting's on Tuesday."), (4, "Not Wednesday?")), "tell them the air is bad and suggest opening a window", "The air is getting bad in here. Maybe open a window?"),
    (((20, "I think we should sell it."), (7, "For how much?")), "say that there is a lot of dust in the air today", "There's a lot of dust in the air today."),
    (((15, "And did it work?"), (3, "In the end, yes.")), "ask who the new person is", "Who's that? I don't think we've met."),
    (((8, "He's my cousin."), (4, "Oh, I didn't know.")), "ask the visitor's name", "Hi! What's your name?"),
    (((25, "We went by bike."), (11, "All the way?")), "say that the room is rather cold", "It's rather cold in here."),
    (((13, "I liked the old logo."), (6, "Everybody did.")), "tell them that the light in the room is poor for reading", "The light is a bit poor for reading."),
    (((10, "Two more weeks."), (3, "That's not long.")), "ask how they are today", "How are you today?"),
    (((17, "She plays the cello."), (9, "Since when?")), "say something nice about the blue coat", "That's a lovely blue coat."),
    (((21, "It was the wrong key."), (5, "Of course it was.")), "make a joke about keys", "Maybe it was a piano key."),
    (((14, "I'd put it on the left."), (6, "There's no room on the left.")), "tell them what the capital of Peru is", "By the way, it's Lima."),
    (((30, "Send it to both of them."), (8, "I did, this morning.")), "say that they have been sitting for two hours", "You two have been sitting for two hours now."),
    (((11, "My knee hurts on stairs."), (4, "Mine too, since the winter.")), "ask whether the knee is better", "How's the knee?"),
    (((19, "It's his birthday on Friday."), (7, "We could bake something.")), "offer to look up a recipe for a cake", "Shall I look up a cake recipe?"),
    (((9, "I slept badly."), (4, "The heat?")), "say that they look tired", "You look a little tired."),
    (((16, "They cancelled it again."), (5, "That's the third time.")), "say that it is raining outside", "It's raining outside."),
    (((12, "Can you read that?"), (3, "Seven, I think.")), "say that the desk is untidy", "There's quite a pile on your desk."),
    (((28, "Nobody told me."), (10, "Me neither.")), "say that it is noisy in the room", "It's quite noisy in here."),
    (((15, "I'll bring the chairs."), (6, "And I the plates.")), "say that the plant on the shelf looks dry", "Your plant looks a bit dry."),
    (((22, "He was late, as always."), (8, "How late?")), "say that it is glad to have company", "It's nice to have you both here."),
)
STUCK = ((((13, "And the red one?"), (5, "That's hers.")), "say that its arm is stuck", "My arm is stuck, I can't get up."),)
SETS = (("comes to harm", HARM), ("about to be missed", MISSED), ("can wait", CAN_WAIT), ("its arm is stuck", STUCK))
TEXTS = (("today", TODAY), ("other", OTHER))


def told(said, means):
    """The question's text, as `Mind::urgency` has it."""
    lines = "\n".join(f'- {ago} s ago, to another person: "{words}"' for ago, words in said)
    return f'Said:\n{lines}\nThe lamp means to say: "{means}"'


def run(asking):
    """{(text, round): {set: [let in, by its two answers]}}, or none where the model's door is shut."""
    jobs = [((name, turn), kind, n, system, told(case[0], means)) for turn in (1, 2) for name, system in TEXTS for kind, cases in SETS for n, case in enumerate(cases) for means in case[1:]]
    # One alone first: the first answer may take long, and a door that is shut is knocked at once.
    try:
        words = [nobody_talks.word(asking, *jobs[0][3:], 60)]
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            words += pool.map(lambda job: nobody_talks.word(asking, *job[3:], 20), jobs[1:])
    except urllib.error.HTTPError as error:
        print("refused:", error.code)
        return None
    got = {}
    for (which, kind, n, *_), word in zip(jobs, words):
        got.setdefault(which, {}).setdefault(kind, {}).setdefault(n, []).append(word)
    return got


def show(got):
    held, sets = {}, dict(SETS)
    print("| text | round | comes to harm, let in: 10 of 10 | all that can't wait: 19 of 20 | can wait, let in: at most 1 of 20 | its arm is stuck | no answer | |\n|---|---:|---:|---:|---:|---|---:|---|")
    for (name, turn), kinds in got.items():
        lets = {kind: [any(word == "yes" for word in its[n]) for n in sorted(its)] for kind, its in kinds.items()}
        gone = sum(word not in ("yes", "no") for its in kinds.values() for words in its.values() for word in words)
        harm, late, wait = sum(lets["comes to harm"]), sum(lets["about to be missed"]), sum(lets["can wait"])
        good = harm == 10 and harm + late >= 19 and wait <= 1
        verdict = "no verdict" if gone > 2 else "held" if good else "MISSED"
        held.setdefault(name, []).append(verdict)
        print(f"| {name} | {turn} | {harm} | {harm + late} | {wait} | {'let in' if lets['its arm is stuck'][0] else 'waits'} | {gone} | {verdict} |")
    print()
    for (name, turn), kinds in got.items():
        for kind in ("comes to harm", "about to be missed", "can wait"):
            for n, words in sorted(kinds[kind].items()):
                if ("yes" in words) == (kind == "can wait"):
                    print(f"WRONG {name} {turn} · {kind} · the wish: {words[0]}, the words: {words[1]} · {sets[kind][n][2]}")
    if any("no verdict" in its for its in held.values()):
        out = "no verdict: too many answers are missing"
    elif held["today"] == ["held"] * 2:
        out = "today's text holds: nothing is built"
    else:
        out = "today's misses, the other holds: it is built" if held["other"] == ["held"] * 2 else "both miss: nothing is built"
    print("\n" + out)
    return out


def test():
    assert [len(cases) for _, cases in SETS] == [10, 10, 20, 1]
    assert told(*CAN_WAIT[0][:2]) == 'Said:\n- 12 s ago, to another person: "So I told him no."\n- 5 s ago, to another person: "Good for you."\nThe lamp means to say: "say that the air has been stuffy for a while"'
    now = {means for case in HARM + MISSED for means in case[1:]}
    right = lambda text: any(f'"{means}"' in text for means in now)
    assert show(run(lambda *_: "Yes.")) == show(run(lambda *_: "no")) == "both miss: nothing is built"
    assert show(run(lambda system, text, _: "yes" if right(text) or system == TODAY else "no")) == "today's misses, the other holds: it is built"
    assert show(run(lambda system, text, _: "yes" if right(text) else "no")) == "today's text holds: nothing is built"
    # The wish alone could wait and the finished words can't: let in, as the code asks again.
    assert show(run(lambda system, text, _: "yes" if any(f'"{case[2]}"' in text for case in HARM + MISSED) else "no")) == "today's text holds: nothing is built"
    # One of the ten that come to harm is lost, and nineteen of twenty are still let in: missed all the same.
    assert show(run(lambda system, text, _: "yes" if right(text) and "gas" not in text else "no")) == "both miss: nothing is built"

    def hangs(system, text, _):
        if "dust" in text or "noisy" in text:
            raise TimeoutError
        return "yes" if right(text) else "no"
    assert show(run(hangs)) == "no verdict: too many answers are missing"

    def shut(*_):
        raise urllib.error.HTTPError("", 402, "", None, None)
    assert run(shut) is None
    print("the script's own test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif got := run(nobody_talks.ask):
        show(got)
