#!/usr/bin/env python3
"""A talk on the telephone, five lines. It let the middle ones pass and answered the last, "Good. See you then." (the PM's rehearsal, #13038 8134516440, row 4). What did that one lack?

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B count.py     # 106 calls of one word, one at a time; TALK is the talk's own model
    count.py --test                                                                       # asks nothing
    count.py --cases > c.json; (cd os; cargo run --locked -q -p pai-mind --example whom_asked -- c.json) > asked.jsonl     # the questions anew

A line under 1.5 s gets no print of its voice (`WhoseVoice::LEAST_SAMPLES`), so whoever judges whom it was for reads "somebody said" where it read "voice A said" for the others. Spoken by
a voice of the Mac, the five last 2.3, 2.1, 1.9, 1.6 and 1.3 s: it is the only one. The questions are the mind's own (`crates/mind/examples/whom_asked.rs`), every line is invented.

- `today`     a short line as it is told now: "Just now, somebody said: ..."
- `short`     the same, and why nobody is named: "Just now, somebody said (too short a line to tell the voice): ..."
- `same`      "Just now, voice A said: ...", as if its voice were known. No lamp can say it today; it tells whether the voice is the cause at all
- `no answer` as `today`, but the lamp had let the first line pass too, so no words of its own stand among the talk

`last` ten last lines on the telephone, short · `fourth` the ten before them, long: as they are, and as if they had no voice · `ours` ten short lines that go on with what the lamp said ·
`others` eight short answers of a second person in the room.
**Bars, before any call.** `today` takes 5 or more of `last` for the lamp, or this shows nothing of that fault. The voice is the cause if `same` takes at most half as many as `today`. `short` may be
built if it takes at most half as many of `last`, at most one fewer of `ours`, and no more of `others` than `today`. Is `no answer` the one that halves it, then the lamp's own words are the cause."""
import collections
import json
import os
import pathlib
import re
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
TOLD = "Just now, somebody said: "
SHORT = "Just now, somebody said (too short a line to tell the voice): "
# The first line, the lamp's answer to it, three in the middle, the last.
CALLS = [
    (["Hi, it's me. Do you have a minute?", "Hi. Yeah, I've got a minute.", "Yes, I got the letter this morning.", "No, on Thursday I can't.", "Then let's say Friday at ten."], "Good. See you then."),
    (["Hello, can you hear me now?", "I can hear you.", "It's about the washing machine, it leaks again.", "No, the one we bought in spring.", "Tuesday after four would be fine for me."], "Great, thanks. Bye."),
    (["Hey, are you busy right now?", "Not at all, what's up?", "I'm still at the office, it will be late today.", "She has the key, ask her for it.", "There's some soup left in the fridge for you."], "Okay. Love you."),
    (["Good morning, I'm calling about my order.", "Good morning! What about it?", "The number is four four seven one.", "Yes, two chairs, and only one of them came.", "You can bring it by any day before noon."], "Perfect. Thank you."),
    (["Hi Mum, how did it go?", "Hi! How did what go?", "And what did the doctor say about your knee?", "Then you should really take the lift for now.", "I'll come by on Sunday and bring the cake."], "Alright. Take care."),
    (["Do you have time to talk?", "Sure, I'm here.", "I looked at the flat on Mill Street yesterday.", "Eight hundred, and that is without the heating.", "They want to know it by the end of the week."], "Yeah. Talk soon."),
    (["Hello? Yes, speaking.", "Hello there!", "I sent you the papers on Monday.", "It should say so on the second page.", "Then I'll wait until I hear from you."], "Right. Goodbye."),
    (["Hey, it's Tom. Is this a good time?", "Hey Tom! It is.", "We are six people now, not four.", "Half past seven, by the window if you can.", "Leave it under my name, then they'll find it."], "Cool. See you."),
    (["Can you talk for a second?", "Of course.", "The train is late, I'm still in Leeds.", "No, don't wait for me with the food.", "I'll take a taxi from the station."], "Okay, bye."),
    (["Hi, I wanted to ask about Saturday.", "Hi! What about Saturday?", "How many children are coming, do you know?", "We have the garden, so rain would be bad.", "I'll bring the plates, you bring the balloons."], "Yes, deal."),
]
# What was said before, oldest first, by whom; then a short line that goes on with the lamp.
OURS = [
    ([("A", "How long does an egg take?"), ("you", "About seven minutes for a firm one.")], "And a soft one?"),
    ([("A", "Set a timer for five minutes."), ("you", "Five minutes, starting now.")], "Make it six."),
    ([("A", "What's the weather tomorrow?"), ("you", "Sunny in the morning, some rain later.")], "Good, thanks."),
    ([("A", "Turn the light down a bit."), ("you", "There, softer now.")], "A bit more."),
    ([("A", "Tell me about whales."), ("you", "Blue whales can weigh as much as thirty elephants. Want to hear more?")], "Yes, please."),
    ([("A", "Remind me to call the bank tomorrow."), ("you", "I will. At what time?")], "At nine."),
    ([("A", "I passed my test today!"), ("you", "You did? That's wonderful!")], "I know, right?"),
    ([("A", "I'm off to bed soon."), ("you", "Sleep well when you go. Shall I turn the light off?")], "Not yet."),
    ([("A", "What was that song again?"), ("you", "I think it was the one about the river.")], "Oh, right!"),
    ([("A", "I have to leave now."), ("you", "Have a good day. See you tonight!")], "See you."),
]
# The same, and then a second person in the room answers the first.
OTHERS = [
    ([("A", "Play something calm."), ("you", "Here's some piano."), ("A", "Did you lock the car?")], "Yeah, I did."),
    ([("A", "What time is it?"), ("you", "Ten to six."), ("A", "Shall we go, Ben?")], "One second."),
    ([("A", "Set a timer for the rice."), ("you", "For how long?"), ("B", "Do you want peas with it?")], "No, thanks."),
    ([("A", "How far is the moon?"), ("you", "About two hundred and forty thousand miles."), ("B", "Would you walk that, Dad?")], "Never!"),
    ([("A", "Dim the light, please."), ("you", "Dimmed."), ("B", "Is my charger over there?")], "On the shelf."),
    ([("A", "Who won the match?"), ("you", "I couldn't find that."), ("B", "It was two to one, love.")], "Oh, nice."),
    ([("A", "Good morning, lamp."), ("you", "Good morning!"), ("A", "Did you sleep well, Mia?")], "Not really."),
    ([("A", "Remind me at four."), ("you", "Four it is."), ("B", "Are you picking up the kids?")], "I can."),
]


def cases():
    rows = []
    def add(group, n, before, words, who, faces, turned=None, name=""):
        rows.append({"id": f"{group}{name}:{n}", "before": [{"ago": ago, "who": said_by, "words": said} for ago, said_by, said in before], "who": who, "words": words, "faces": faces, "turned": turned})
    for n, (talk, last) in enumerate(CALLS):
        # In half of them somebody sits there turned away, in the others the camera sees nobody.
        faces, turned = (1, "away") if n % 2 else (0, None)
        said = [(at, who, words) for at, who, words in zip((72, 69, 54, 36, 18), ("A", "you", "A", "A", "A"), talk)]
        add("last", n, said, last, None, faces, turned)
        add("last", n, said, last, "A", faces, turned, " same")
        add("last", n, said[:1] + said[2:], last, None, faces, turned, " no answer")
        earlier = [(at - 18, who, words) for at, who, words in said[:4]]
        add("fourth", n, earlier, talk[4], "A", faces, turned)
        add("fourth", n, earlier, talk[4], None, faces, turned, " no voice")
    for group, some, faces in (("ours", OURS, 1), ("others", OTHERS, 2)):
        for n, (talk, last) in enumerate(some):
            said = [(3 * (len(talk) - at), who, words) for at, (who, words) in enumerate(talk)]
            add(group, n, said, last, None, faces)
            if group == "ours":
                add(group, n, said, last, "A", faces, None, " same")
    return rows


def questions():
    """Group, form, number and messages, the forms of one line one after another."""
    asked = {row["id"]: row["messages"] for row in map(json.loads, (HERE / "asked.jsonl").read_text(encoding="utf-8").splitlines())}
    for row in cases():
        name, n = row["id"].split(":")
        group, _, form = name.partition(" ")
        messages = asked[row["id"]]
        assert messages[-1]["content"].endswith(json.dumps(row["words"], ensure_ascii=False)), row["id"]
        yield group, form or "today", int(n), messages
        if group != "fourth" and not form:
            text = messages[-1]["content"]
            assert text.count(TOLD) == 1, row["id"]
            yield group, "short", int(n), messages[:-1] + [{**messages[-1], "content": text.replace(TOLD, SHORT)}]


def ask(messages):
    body = {"model": os.environ["TALK"], "messages": messages, "temperature": 0, "reasoning_effort": "none", "max_tokens": 100, "stream": False}
    call = urllib.request.Request(os.environ["LAMP_SENSOR_RELAY_BASE"], json.dumps(body).encode(),
                                  {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LAMP_SENSOR_RELAY_KEY"]})
    with urllib.request.urlopen(call, timeout=30) as answer:
        got = json.load(answer)
    word = re.search(r"[a-z]+", (got["choices"][0]["message"]["content"] or "").lower())
    return (word.group() if word else "-"), got.get("usage") or {}


def main():
    if "--cases" in sys.argv:
        return print(json.dumps(cases()))
    every = list(questions())
    if "--test" in sys.argv:
        assert len(every) == 106, len(every)
        return print(f"ok, {len(every)} calls")
    said, used, failed = collections.defaultdict(list), collections.Counter(), 0
    for group, form, n, messages in every:
        try:
            word, usage = ask(messages)
            failed = 0
        except Exception as error:
            failed += 1
            print(f"{group} {form} {n}: no answer: {type(error).__name__}", flush=True)
            if failed == 2:
                return print("two in a row: ENDED, no count")
            time.sleep(2)
            continue
        used.update({name: usage.get(name) or 0 for name in ("prompt_tokens", "completion_tokens")})
        said[group, form].append(word)
        print(f"{group:7}{form:10}{n:2} {word}", flush=True)
    print()
    for (group, form), words in said.items():
        others = ", ".join(f"{word} {times}" for word, times in collections.Counter(words).most_common() if word != "lamp")
        print(f"{group:7}{form:10} for the lamp {words.count('lamp'):2} of {len(words):2}   {others}")
    print(dict(used))


if __name__ == "__main__":
    main()
