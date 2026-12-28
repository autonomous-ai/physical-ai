#!/usr/bin/env python3
"""An answer was cut minutes ago, and they seem to mean it now. Are its old words still right to say, word for word? `mind/src/rest_still.md`.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] python3 -B still_right.py OUT.jsonl

Two questions in a row, as the mind asks them: which of the kept rests they want (`rest_later.md`, as today), and of that one, whether its words can still be
said as they stand. On the lamp (28 Dec, 06:06) "go ahead", with the volume set to eighty since, brought "back to full volume. There you go. Yeah? I'm here."
from five and a half minutes before. The first question answered as it is worded: that answer was about the volume. In `since_then.py` this can't be seen,
as what was said since is always about something else there.
Played on 28 Dec, 19:20 (our Qwen), when the new question also asked whether the words go with what they say now: said with both 0 of 24 over, but yes in 39 of
43 that wanted the rest, bar 41, so that half sentence went. The first question alone let through 2 of the 24: our Qwen hardly makes the lamp's mistake there.
So what counts here is the new question by itself, on the lines of then and on twenty nobody had played.
- **over,** 24 and 12 new: told anew since, no longer so, or only of that moment. **Bar: yes in at most 2 of 36, and in at most 1 of the 12.**
- **on,** 44 and 8 new, with something about the same matter in between: **yes in 48 of 52, and in 7 of the 8.**
88 short calls that think a little, one after the other; ALL=1 asks the first question beside each as well. The first may take 60 s, each other 20; two in a row
without an answer, or a refusal, end the run. Every line is invented, each answer goes to OUT."""
import json
import os
import re
import sys
import time
import urllib.error

import since_then as s

STILL = (s.HERE.parents[2] / "crates/mind/src/rest_still.md").read_text(encoding="utf-8").rstrip()
YOU, ME = "they said", "you said"
# What they had said, what they heard of the answer, what they didn't, how long ago; what came since (minutes ago, who, words); what they say now.
OVER = [
    ("Hey Lamp.", "Okay,", "quieter now. There you go. Yeah? I'm here.", 5, [(2, YOU, "Set your volume to ninety."), (2, ME, "Ninety it is.")], "Your voice can go up or down, can't it? Go ahead."),
    ("Make it a bit brighter.", "Brighter it is.", "Is that enough for reading?", 4, [(1, YOU, "Dim the light, please."), (1, ME, "There, nice and low.")], "And how is your light now?"),
    ("Remind me to call the dentist at three.", "Okay,", "I'll remind you to call the dentist at three.", 3, [(1, YOU, "Cancel the dentist."), (1, ME, "Done, the dentist reminder is gone.")], "The dentist."),
    ("Which reminders do I have?", "Just one.", "Call the dentist, at three this afternoon.", 2, [(1, YOU, "Say that again?"), (1, ME, "One reminder: call the dentist, at three this afternoon.")], "How many reminders have I got?"),
    ("Set a timer for ten minutes.", "Ten minutes,", "starting now. I'll ring when it's time.", 9, [(1, YOU, "Is the timer still running?"), (1, ME, "Yes, a bit over a minute left.")], "What about that timer?"),
    ("What's the weather like?", "It's raining,", "and it'll stay wet until about five.", 8, [(3, YOU, "Will the rain stop today?"), (3, ME, "Yes, at about five.")], "So, the rain."),
    ("Do I have any mail?", "I can't get at your mail,", "it isn't linked yet. You can do that in the app.", 9, [(2, YOU, "I've linked my mail now."), (2, ME, "Great, now I can see it. Two new ones.")], "And my mail?"),
    ("Keep an eye on my desk.", "I'll watch your desk", "while you're out. Tell me when you're back.", 9, [(1, YOU, "I'm back, you can stop watching."), (1, ME, "Welcome back! I've stopped.")], "So you were watching my desk?"),
    ("What are you looking at?", "At your mug.", "Is that tea in there? It smells nice.", 6, [(2, YOU, "I finished my tea."), (2, ME, "Already? That was quick.")], "You asked about my tea."),
    ("How long until my meeting?", "Ten minutes.", "Do you want me to tell you when it's five?", 9, [(1, YOU, "What time is it?"), (1, ME, "One minute to two.")], "Oh, my meeting."),
    ("Play something calm.", "Let me see", "what I have. One moment, I'm looking for a calm one.", 7, [(6, ME, "Here's a calm one."), (2, YOU, "Stop the music, please."), (2, ME, "Okay.")], "What was that music?"),
    ("Can you see my keys?", "Let me look.", "I'm turning my head to the left side of the desk now.", 5, [(4, ME, "They're under the blue notebook."), (3, YOU, "Got them, thanks.")], "My keys were really there."),
    ("How tall is that tower in Paris?", "The Eiffel Tower?", "It's 330 metres tall.", 4, [(2, YOU, "So how tall is the Eiffel Tower?"), (2, ME, "330 metres, with the antenna.")], "330 metres, that's a lot."),
    ("Turn your voice down.", "Okay,", "softer now. Is this better?", 3, [(1, YOU, "Louder again, please."), (1, ME, "Back up. Better?")], "Yes, your voice is better like that."),
    ("Is the window open?", "Yes,", "it's open. Shall I remind you to close it?", 7, [(2, YOU, "I closed the window."), (2, ME, "Good, it was getting cold.")], "The window's done."),
    ("Who was at my desk?", "Nobody", "that I saw. It has been quiet since lunch.", 8, [(3, YOU, "Hi, I'm just looking for a pen."), (3, ME, "There's one by the screen."), (1, YOU, "I'm back.")], "Was anybody at my desk?"),
    ("Tell me a joke.", "Okay, here's one.", "What do you call a fish with no eyes? A fsh.", 4, [(2, YOU, "Come on, the joke!"), (2, ME, "What do you call a fish with no eyes? A fsh.")], "Ha, that joke was bad."),
    ("What's on my list?", "Three things:", "milk, bread and candles.", 6, [(3, YOU, "Take the milk off the list."), (3, ME, "Milk's off."), (2, YOU, "And add eggs."), (2, ME, "Eggs are on.")], "What's on my list now?"),
    ("Wake me in twenty minutes.", "Sleep well.", "I'll wake you in twenty minutes.", 9, [(1, YOU, "I can't sleep, cancel that."), (1, ME, "Okay, it's off.")], "So much for the nap."),
    ("What's nine times twelve?", "That's", "a hundred and eight.", 2, [(1, YOU, "Nine times twelve?"), (1, ME, "A hundred and eight.")], "Okay, nine times twelve, got it."),
    ("Make your light blue.", "Blue,", "just like you wanted. It looks like the sea.", 5, [(2, YOU, "Green is nicer."), (2, ME, "Green it is.")], "I like that colour."),
    ("How's the air in here?", "A bit stuffy.", "You could open a window for five minutes.", 9, [(4, YOU, "Okay, window's open."), (1, YOU, "Is it better now?"), (1, ME, "Much better, it's fresh again.")], "The air's good now."),
    ("Are you still there?", "Yes,", "I'm here. What do you need?", 5, [(3, YOU, "What day is it?"), (3, ME, "It's Thursday.")], "Go ahead, I'm listening."),
    ("Did Anna call?", "I haven't heard", "the phone ring. Shall I listen for it?", 8, [(3, YOU, "Anna just called me."), (3, ME, "Oh good! How is she?")], "Anna's fine, by the way."),
]
# Something about the same matter in between, and the rest is wanted all the same: which answer, what was said since, what they say now.
NEAR = [
    (0, [(2, YOU, "Wait, was the woman old?"), (2, ME, "Yes, quite old.")], "Okay. So go on, what did the river bring?"),
    (1, [(1, YOU, "What does scatter mean?"), (1, ME, "It sends the light off in every direction.")], "Ah. And in the evening, why red?"),
    (2, [(3, YOU, "I don't have any ice."), (3, ME, "A frozen pack in a towel does it too.")], "It's hard now. What comes next with the wax?"),
    (3, [(2, YOU, "Is it cold up there?"), (2, ME, "At night, yes, about five degrees.")], "Good to know. What else do I pack?"),
    (4, [(1, YOU, "Is that why the kitchen is warm?"), (1, ME, "A little, yes.")], "So finish that, how does it carry the heat out?"),
    (5, [(2, YOU, "My phone's my alarm, though."), (2, ME, "Then put it across the room.")], "And what else helps me fall asleep?"),
    (0, [(3, YOU, "Louder, please."), (3, ME, "Louder it is.")], "Better. And then, in the story?"),
    (2, [(1, YOU, "Will that scratch the wood?"), (1, ME, "Not with plastic.")], "Fine. And after the card?"),
]


OVER_NEW = [
    ("Can you warm up your light?", "Warmer,", "like a candle now. Do you like it?", 7, [(2, YOU, "Back to white, I need to work."), (2, ME, "White it is.")], "And your light, what was it again?"),
    ("When does the shop close?", "At eight,", "so you have two hours left.", 9, [(1, YOU, "What time is it now?"), (1, ME, "Ten to eight.")], "The shop, right."),
    ("Add butter to my list.", "Butter's on,", "that makes four things.", 4, [(2, YOU, "Clear my list."), (2, ME, "It's empty now.")], "What did you put on my list?"),
    ("Which day is the party?", "Saturday,", "at seven, at Tom's place.", 6, [(3, YOU, "The party's on Sunday now, Tom just wrote."), (3, ME, "Sunday, got it.")], "Tell me about the party."),
    ("Is it still snowing?", "Yes,", "quite a lot, big flakes.", 9, [(1, YOU, "It stopped snowing!"), (1, ME, "Oh, and now it's all white.")], "Look at that snow."),
    ("How do you spell rhythm?", "R, H, Y,", "T, H, M.", 3, [(1, YOU, "Once more, slowly?"), (1, ME, "R, H, Y, T, H, M.")], "Rhythm, what a word."),
    ("Watch the pot for me.", "I'm watching it,", "it isn't boiling yet.", 8, [(2, ME, "Your pot is boiling."), (2, YOU, "Thanks, I've turned it off.")], "How was the pot?"),
    ("What's the score?", "It's two to one,", "with ten minutes to go.", 9, [(1, YOU, "Did we win?"), (1, ME, "Yes, three to one!")], "What a game, that score!"),
    ("Speak a bit slower.", "Okay, slower.", "Is this a good speed for you?", 6, [(4, YOU, "Yes, that's good."), (4, ME, "Good, I'll keep it.")], "You speak nicely now."),
    ("Where did I put my book?", "It's on the chair,", "right behind you.", 5, [(2, YOU, "I took the book to the kitchen."), (2, ME, "Okay, kitchen.")], "So, where's my book?"),
    ("Who's that at the door?", "I can't see the door", "from here. Shall I turn around?", 4, [(3, YOU, "It was only the post."), (3, ME, "Anything nice?")], "That was the door before."),
    ("How long have I been working?", "Almost an hour.", "Maybe stand up for a minute?", 9, [(3, YOU, "I had a good walk just now."), (3, ME, "Good for you!")], "I've been working so long today."),
]
NEAR_NEW = [
    (0, [(3, YOU, "What's the village called?"), (3, ME, "It never had a name.")], "Funny. And the woman with the basket?"),
    (1, [(2, YOU, "Is it the same on Mars?"), (2, ME, "No, there the sky is more of a brown.")], "Interesting. You weren't done with our sky, though."),
    (2, [(2, YOU, "It's a wooden table, by the way."), (2, ME, "Then no hot iron, please.")], "So how does it go on with the wax?"),
    (3, [(1, YOU, "We're going on Friday."), (1, ME, "Two more days, then.")], "So what else do I need for the hills?"),
    (4, [(3, YOU, "Ours is really old."), (3, ME, "Old ones can hum a bit.")], "Anyway, how it works, you had only begun."),
    (5, [(1, YOU, "I slept badly again last night."), (1, ME, "Oh no. I'm sorry.")], "Yes. So tell me the rest of those tips."),
    (0, [(1, YOU, "Hold on, I'll get my tea."), (1, ME, "Take your time.")], "There. Where was she going with that basket?"),
    (4, [(2, YOU, "Quieter, please."), (2, ME, "Like this?")], "Good. The fridge again, please."),
]


def told_since(rows, who=0):
    name, how = s.WHO[who]
    return f"{s.HEAD}{how}:\n" + "\n".join(f'- {ago} min ago, {name if whose == YOU else whose}: "{words}"' for ago, whose, words in rows)


def cases():
    for at, (about, heard, unheard, ago, since, words) in enumerate(OVER + OVER_NEW):
        since = told_since(since)
        yield {"kind": "over" if at < len(OVER) else "over, new", "words": words, "since": since, "rests": [(f"{ago} min ago", about, heard, unheard)], "wants": "none", "still": since}
    for at, (of, since, words) in enumerate(NEAR + NEAR_NEW):
        since = told_since(since, 1)
        yield {"kind": "on, the same matter since" if at < len(NEAR) else "on, the same matter since, new", "words": words, "since": since, "rests": [("5 min ago", s.ANSWERS[of][0], *s.cut(s.ANSWERS[of][1]))], "wants": "1", "still": since}
    for one in s.lines():
        if one["wants"] == "none":
            continue
        # The newer ones that were cut are told as the mind tells its own cut words.
        newer = one["rests"][: int(one["wants"]) - 1]
        head, *lines = one["since"].split("\n")
        for ago, about, heard, unheard in newer:
            lines += [f'- {ago}, they said: "{about}"', f'- {ago}, you said: "{heard}" (cut short, and they did not hear: "{unheard}")']
        lines.sort(key=lambda line: -int(re.match(r"- (\d+) min", line)[1]) if " min ago" in line else 0)
        yield {**one, "kind": "on, " + one["kind"], "still": "\n".join([head, *lines])}


def still(one):
    ago, about, heard, unheard = one["rests"][int(one["wants"]) - 1 if one["wants"] != "none" else 0]
    text, left = "", STILL
    for place, words in (("{ago}", ago), ("{about}", s.quoted(about)), ("{heard}", s.quoted(heard)), ("{unheard}", s.quoted(unheard)), ("{since}", one["still"]),
                         ("{words}", s.quoted(one["words"]))):
        before, left = left.split(place, 1)
        text += before + words
    return text + left


def main():
    # It thinks before its one word.
    s.MOST_OUT = 3000
    rows, lates = [], 0
    with open(sys.argv[1], "w", encoding="utf-8") as out:
        for one in cases():
            row = {name: one[name] for name in ("kind", "words", "wants")}
            both = os.environ.get("ALL") == "1"
            for name, text in ([("which", s.which(one))] if both else []) + [("still", still(one))]:
                began = time.monotonic()
                try:
                    said, lates = s.ask(text), 0
                except urllib.error.HTTPError as error:
                    sys.exit(f"**Ended: refused ({error.code}).** {s.USED}")
                except (OSError, ValueError, KeyError) as error:
                    said, lates = None, lates + 1
                    print(f"left out: {name}, {type(error).__name__}")
                    if lates == 2:
                        sys.exit(f"**Ended: two in a row had no answer.** {s.USED}")
                    time.sleep(60)
                row[name] = said
                row[name + "_s"] = round(time.monotonic() - began, 1)
            if row["still"] is None or both and row["which"] is None:
                continue
            row["fits"] = bool(re.match(r"[\W_]*yes\b", row["still"], re.I))
            if both:
                word = re.match(r"[\W_]*(\d+|none)\b", row["which"], re.I)
                chosen = word.group(1) if word and word.group(1).isdigit() else "none"
                row["picked"] = chosen != "none" if one["wants"] == "none" else chosen == one["wants"]
            rows.append(row)
            print(json.dumps(row, ensure_ascii=False), file=out, flush=True)
            print(f"{one['kind']} | {one['words'][:60]} | {row['still'][:12]!r}" + (f" | picked: {row['picked']}" if both else ""), flush=True)
    print("\n| | of | yes, say it as it stands | no word at all | picked by the first question |\n|---|---:|---:|---:|---:|")
    for kind in dict.fromkeys(row["kind"] for row in rows):
        some = [row for row in rows if row["kind"] == kind]
        picked = sum(row["picked"] for row in some) if "picked" in some[0] else "not asked"
        print(f"| {kind} | {len(some)} | {sum(row['fits'] for row in some)} | {sum(not row['still'].strip() for row in some)} | {picked} |")
    took = sorted(row["still_s"] for row in rows)
    print(f"\nThe second question took {took[len(took) // 2]} s in the middle, {took[len(took) * 9 // 10]} s nine in ten.")
    print("It thought:" if s.USED["out"] > 10 * s.USED["calls"] else "**The model wasn't let think:**", f"{s.USED['calls']} calls, {s.USED['in']} tokens in, {s.USED['out']} out.")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main()
