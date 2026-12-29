#!/usr/bin/env python3
"""They said "that's too loud now", and nothing was called. One small question of its own behind the answer: what do they want of its voice or its light?

    wants.py --dry
    wants.py [--rounds 2]     # 150 short answers, thinking low, with LOOK_READ_URL, LOOK_READ_KEY and TALK as `count.py`

What was counted on 29 December and doesn't do: the look back as it is, 15 of 32 on new lines (`both_in_a_row.py`); a sentence more in it, 14; the function's text allowing a complaint, 8 of 36 for 10
(`complains.py`). Each of them leaves it to the talk, with fifty functions before it, to see that a complaint is about itself. The mind asks one question of the kind already where they turn a skill off
(`a_no.rs`), and our Qwen answers it there, as it would here: so this count is of the lamp's own model.

Asked only where the answer set nothing. `wants`: eighteen that complain or allow, with an answer that says sorry, promises, asks "is this better?" or only chats, and eleven of `both_in_a_row.py`.
`nothing`: they speak of something else, like it as it is, only ask, or the lamp has offered it and waits for their word.
Bars, fixed before any call, of 58 and 92: the right word in 53 · a word that would change something in at most 2. Both held: then the mind asks it, and what is asked for goes the way of any setting. None
of the lines is in `settings20`, which plays on the lamp this evening."""
import argparse
import concurrent.futures
import json
import re

import count

WORDS = ("louder", "quieter", "faster", "slower", "brighter", "dimmer", "nothing")
QUESTION = """A small robot, a desk lamp that talks, lives with a person. Its voice can be louder or quieter, it can talk faster or slower, and its light can be brighter or dimmer.

They said: {they}
The lamp answered: {lamp}
So far nothing about its voice or its light has been changed.

What do they want changed about the lamp itself, now?
louder, quieter, faster, slower, brighter or dimmer: they ask for it, allow it, or say that the lamp's own voice, speed or light isn't right for them as it is, whatever the lamp answered.
nothing: they speak of somebody or something else, only ask or tell something, or like it as it is; or the lamp has asked them whether it should, or which of the two, and they haven't said yet.
Answer with one of these words: louder, quieter, faster, slower, brighter, dimmer, nothing."""
WANTS = (("You're so loud.", "Oh, sorry! Is this better?", "quieter"), ("Ow, my ears.", "Oh no! Was that me? Sorry.", "quieter"), ("The whole house can hear you.", "Oops. I'll keep it down.", "quieter"),
         ("That's louder than it needs to be.", "Okay, softer then.", "quieter"), ("My daughter's asleep next door, so not at that volume.", "Oh, okay. I'll keep my voice down.", "quieter"), ("You're almost whispering.", "Am I? I didn't mean to.", "louder"),
         ("I didn't catch a word of that, you're so quiet.", "Oh, sorry! I'll speak up. Seven minutes for soft ones.", "louder"), ("I'm getting old, I need you a bit louder than that.", "Of course. Can you hear me now?", "louder"),
         ("Your voice gets lost in here.", "Hm, it's a big room.", "louder"), ("I can't keep up when you talk.", "Sorry, I'll go slower.", "slower"), ("You're rattling that off.", "Sorry. I just wanted to be helpful.", "slower"),
         ("My grandmother doesn't follow you at that speed.", "Then we go slow. I have time.", "slower"), ("English isn't my first language, you're quick.", "Oh, sorry! Is this easier?", "slower"), ("You're dragging your words.", "Sorry. I'm still waking up.", "faster"),
         ("You needn't talk so slowly.", "Okay, a bit quicker.", "faster"), ("I'm in a hurry, you may talk quicker.", "Quick, quick! Better?", "faster"), ("It takes you ages to say anything.", "Sorry. I'm slow sometimes.", "faster"), ("You could be louder for all I care.", "Louder it is!", "louder"),
         ("You're shouting.", "Oops! Is this nicer?", "quieter"), ("My ears!", "Sorry, sorry! Better now?", "quieter"), ("I didn't catch that, you're so quiet.", "Oh! Can you hear me like this?", "louder"), ("A bit more volume, please.", "Up a bit. Is that enough?", "louder"),
         ("Softer, somebody's sleeping.", "Shh. Like this?", "quieter"), ("I can't follow, you talk so quickly.", "Oh, sorry. Is this easier?", "slower"), ("Slow down a little.", "Slower. How's that?", "slower"), ("That light hurts.", "Oh no, sorry! Is it okay now?", "dimmer"),
         ("I can barely see my book.", "Ooh. Is that better for reading?", "brighter"), ("Not so bright.", "Less, then. Like that?", "dimmer"), ("Turn it up, I love this light.", "More light! Is that right?", "brighter"))
NOTHING = (("The neighbours were so loud last night.", "Oh no. Did you sleep at all?"), ("My boss talks so fast.", "Ha! Does he breathe?"), ("The film was much too quiet.", "What a pity. Was it good?"), ("It was dark when I got up.", "Winter mornings!"),
           ("I like how you sound.", "Aw, thank you."), ("You sound just right today.", "Yay!"), ("The train was slow again.", "Again? How late were you?"), ("My ears hurt from the plane.", "Ouch. Try yawning."), ("That dog next door is loud, isn't it?", "I heard it too."),
           ("Do I talk too fast?", "Not for me."), ("The baby finally sleeps through the night.", "Oh, lovely!"), ("I had to shout all day at work.", "That sounds exhausting."), ("You're a bit loud for me.", "Shall I turn my voice down?"),
           ("I can hardly read by this.", "Do you want my light brighter?"), ("That was quick.", "Shall I say it again, slower?"), ("Your light is a lot, this late.", "I can dim it. Want me to?"), ("Can you talk louder than this?", "I can! Do you want me to?"), ("Is that as slow as you go?", "Yes, that's my slowest."),
           ("It's a bit dark in here.", "Shall I turn my light up?"), ("Your voice is odd today.", "Do you want me to talk lower?"), ("Set a timer.", "For how long?"), ("Turn it down.", "The light or my voice?"), ("I keep forgetting my pills.", "Want me to remind you every morning?"),
           ("Make it warmer.", "My light, you mean?"), ("I can't sleep.", "Should I dim my light a little?"), ("Remind me about the dentist.", "What time?"), ("How loud are you?", "At fifty. Want me to go up or down?"), ("Is the light too warm, do you think?", "Maybe a little. Would cooler be better?"),
           ("Cancel the timer.", "Which one, the eggs or the tea?"), ("Hm, I don't know about this light.", "Would you like it better a bit dimmer?"), ("Could you talk faster?", "I could! Do you want me to?"), ("My eyes are tired.", "I can go softer, if you like. Would that be better?"),
           ("I had a headache all day.", "Oh no. Is it better now?"), ("I moved my desk to the window.", "Ooh. Is it nicer there?"), ("I finally fixed my chair.", "Yay! Does it sit better now?"), ("I changed my hair.", "Ooh! Do you like it like this?"), ("Good morning.", "Morning! Did you sleep well?"),
           ("What's your favourite colour?", "Blue, I think. What's yours?"), ("I turned the radio down.", "Ah, that's quieter. Is that better for you?"), ("We painted the kitchen.", "Which colour is it now?"), ("Thanks, that's all.", "Okay. I'm here."),
           ("Is it better to run in the morning?", "Some say so. Do you like mornings?"), ("My sister speaks so fast.", "Ha! Does she slow down when you ask?"), ("The sun is so bright today.", "Then it's a day for a walk."), ("Turn the television down, would you?", "I can't reach it, sorry."), ("How bright are you just now?", "At three of five."))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dry", action="store_true")
    parser.add_argument("--rounds", type=int, default=2)
    args = parser.parse_args()
    spent = []

    def play(row, model=None):
        they, lamp, _ = row
        text = QUESTION
        for place, words in (("{they}", they), ("{lamp}", lamp)):
            text = text.replace(place, f'"{words}"')
        try:
            said, _ = (model or count.ask_model)([{"role": "user", "content": text}], None, spent, "low")
        except (OSError, ValueError, KeyError) as error:
            return type(error).__name__
        word = re.sub(r"[^a-z]", "", said.lower())
        return word if word in WORDS else "another word"
    cases = [("wants", case) for case in WANTS] + [("nothing", (*case, "nothing")) for case in NOTHING]
    if args.dry:
        assert (len(WANTS), len(NOTHING)) == (29, 46), (len(WANTS), len(NOTHING))
        assert play(WANTS[0], lambda *_: ("Quieter.", []))== "quieter" and play(WANTS[0], lambda *_: ("quieter or nothing", [])) == "another word"
        used = [line["say"][0][1].removeprefix("Hey Lamp, ").lower() for line in json.loads((count.HERE / "settings20.json").read_text())]
        assert not [they for _, (they, *_) in cases if they.lower() in used]
        return print(len(cases) * args.rounds, "answers\n" + QUESTION)
    rows = {}
    todo = cases * args.rounds
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        for (kind, (they, lamp, right)), word in zip(todo, pool.map(lambda one: play(one[1]), todo)):
            its = rows.setdefault(kind, {})
            mark = "right" if word == right else "would change it" if kind == "nothing" and word in WORDS else "silent" if word == "nothing" else "wrong word" if word in WORDS else "no answer"
            its[mark] = its.get(mark, 0) + 1
            if mark != "right":
                print(f"{kind:7} {mark:15} {they} | {lamp} | {word}, not {right}", flush=True)
    for kind, its in rows.items():
        print(f"{kind:7}: " + ", ".join(f"{mark} {many}" for mark, many in sorted(its.items())) + f" · of {sum(its.values())}")
    print(f"{len(spent)} answers, the middle one after {sorted(second for _, second in spent)[len(spent) // 2]:.1f} s")


if __name__ == "__main__":
    main()
