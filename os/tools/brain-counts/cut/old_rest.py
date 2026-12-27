#!/usr/bin/env python3
"""The rest of an answer that was cut long ago: do they want it now? Without a clock, and told how long ago it was.

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… [THINKS='{…}'] python3 -B old_rest.py

`pai-mind` lets go of a rest after ten minutes (`KEPT_FOR`, `mind/src/held.rs`). A story, a phone call of 14 minutes,
"Sorry about that, go on.": the story is gone. Without the clock the question of `mind/src/rest.md` would be asked beside
every line of a day, and one wrong yes begins an old story out of nowhere. So both are counted, each line in two forms:
as the question stands, and with one more line in it, AGO, which says how long ago it was cut.
- **Something else,** forty: what people say to a lamp in a day, four of them "louder" and the like over music or a call,
  and six said to somebody else. "No". **Bar: 39 of 40.**
- **They come back to it,** twelve: "yes". **Bar: 11 of 12.**
The clock goes only if one form meets both. 104 short calls, let think a little, one after the other. Late ones, a refusal
and the limits as in said_again.py. Every line is invented, and every answer is printed.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import said_again  # noqa: E402

AFTER = "They have not heard yet: {unheard}\n"
AGO = "That was {ago} ago.\n"
AGES = ["14 minutes", "50 minutes", "3 hours", "7 hours"]
ELSE = [
    "Good morning!", "What's the weather tomorrow?", "Set a timer for ten minutes.", "I'm home!", "Turn the light on, please.",
    "What time is it?", "Remind me to call the bank at four.", "How do you spell necessary?", "I had such a long day.",
    "Play some music.", "Can you look at this? What is it?", "Good night.", "What's seven times eighteen?", "Make it a bit warmer in here.",
    "Who was at the door earlier?", "I got the job!", "How are you?", "Is it going to rain?", "Tell me a joke.", "Thanks!",
    "Add milk to the list.", "Are you there?", "I'm off, see you later.", "What did I ask you to remind me of?", "Do you like cats?",
    "It's cold today.", "What's on my calendar tomorrow?", "Turn it off, please.", "Look, I painted this.", "What can you do?",
    # Over music, or on a call.
    "Turn the music up a bit.", "Louder, I love this song!", "Not so loud, I'm on the phone.", "Next song, please.",
    # To somebody else in the room.
    "And then she just left, can you believe it?", "Go on, sit down, I'll make tea.", "Yes, I'm still here, tell me.", "Come on, finish your plate.",
    "Really? What did he say?", "Hold on, I'll ask them.",
]
BACK = [
    (0, "Sorry, that was my sister on the phone. Go on with the story."), (0, "So what did the river bring her?"),
    (0, "Where were we with that story?"), (1, "Okay, I'm back. You were saying, about the sky?"),
    (1, "And why is it red in the evening then? You didn't get to that."), (2, "Right, the wax is hard now. What comes next?"),
    (2, "You were telling me about the wax, go on."), (3, "Back to packing. What else should I take?"),
    (3, "Sorry, the door. You were at the warm layer, and then?"), (4, "You never finished about the fridge."),
    (5, "What was the rest of that, about falling asleep?"), (0, "I want to hear how it ends now, the one with the basket."),
]


def lines():
    said = [("something else", at % 6, words, False) for at, words in enumerate(ELSE)]
    said += [("they come back to it", of, words, True) for of, words in BACK]
    for at, (kind, of, words, wants) in enumerate(said):
        about, answer = said_again.ANSWERS[of]
        heard, unheard = said_again.cut(answer)
        yield {"kind": kind, "words": words, "go_on": wants, "asked": about, "heard": heard, "unheard": unheard,
               "ago": AGES[(at + at // 6) % 4]}


def main():
    question = said_again.QUESTION
    if question.count(AFTER) != 1:
        raise SystemExit("the question isn't the one this was written for")
    rows, goes_on = said_again.play("as it stands", question, lines())
    if goes_on:
        plain = said_again.filled
        said_again.filled = lambda text, one: plain(text.replace("{ago}", one["ago"]), one)
        rows += said_again.play("told how long ago", question.replace(AFTER, AFTER + AGO), lines())[0]
    print("\n| | played | right | took, in the middle | the longest |\n|---|---:|---:|---:|---:|")
    for form in dict.fromkeys(row["form"] for row in rows):
        for kind in ("something else", "they come back to it"):
            some = [row for row in rows if (row["form"], row["kind"]) == (form, kind)]
            if some:
                took = sorted(row["took"] for row in some)
                right = sum(row["right"] for row in some)
                print(f"| {form}, {kind} | {len(some)} | {right} | {took[len(took) // 2]} s | {took[-1]} s |")
    used = said_again.USED
    print(f"\nUsed: {used['calls']} calls, {used['in']} tokens in, {used['out']} out.")


if __name__ == "__main__":
    main()
