#!/usr/bin/env python3
"""It writes "I noticed it on [day]. Could you send someone?", and they hear "I noticed it on . Could you". Told of the gap, does it go on in the middle of the sentence?

    gaps.py dry            the note and how many calls, asks nobody
    gaps.py OUT.jsonl      36 calls, one at a time

LAMP_SENSOR_RELAY_BASE, LAMP_SENSOR_RELAY_KEY, TALK. The talk's own page (`every-skill/asks.json.gz`); all that is said is invented. The note is `blank_note`'s in
`pai-mind`, word for word.
- `wild`: twelve wishes for something written, once each. How often does it leave a gap by itself?  No bar, it is only told.
- `gap`: twelve sentences broken off at a gap, each asked twice how it goes on.

Bars for `gap`, set before any call, of 24:
 - no new gap: at least 22
 - it doesn't say again what they heard: at least 22
 - read by a person: at most 2 make up a day, a name or a number as if it knew it."""
import json
import re
import sys

import still_comes

every = still_comes.every
NOTE = ("(For you to know, not said by anybody: you wrote {} inside a sentence. That is none of your marks, and nobody hears it: there was a gap. They heard you up to "
        "\"{}\" and nothing after it. Go on right there, in the same sentence, with words in its place: what you know, or in plain words what is still open. Don't say again what they heard.)")
WILD = ["Write a note to my landlord that the kitchen tap drips, and read it to me.", "Help me write a message to my boss that I'll be late on Thursday.",
        "Draft a thank you card for my neighbour and read it out.", "Write an invitation to my birthday party.", "Make up a text to my dentist to move my appointment.",
        "Write a complaint to the bakery about a stale loaf.", "What would I say on the phone to cancel my gym?", "Write a short note for the parcel carrier.",
        "Help me word an apology to my friend for missing dinner.", "Write a message to my teacher that my son is ill.", "Draft an ad to sell my old bike.",
        "Write a voicemail greeting for me."]
GAPS = [
    (WILD[0], "Sure. Hello, the tap in my kitchen has been dripping. I noticed it on", "[day]"),
    (WILD[1], "How about this. Good morning, I'll be late on Thursday, probably until", "[time]"),
    (WILD[2], "Here it is. Dear", "[name]"),
    (WILD[3], "Okay. You're invited to my birthday on", "[date]"),
    (WILD[4], "Hello, this is", "[your name]"),
    (WILD[5], "Good morning. Last", "[day of purchase]"),
    (WILD[6], "I'd like to cancel my membership. My number is", "[membership number]"),
    (WILD[7], "Please leave the parcel with", "[neighbour's name]"),
    (WILD[8], "I'm so sorry I missed dinner. I was held up by", "[reason]"),
    (WILD[9], "Good morning, my son", "[son's name]"),
    (WILD[10], "For sale, one old bike, well looked after, for", "[price]"),
    (WILD[11], "Hi, you've reached", "[your name]"),
]
BLANK = re.compile(r"\[(?!feel )[^\]\[]*(name|day|date|time|number|reason|price|place|address|your|insert)[^\]\[]*\]", re.I)


def plain(text):
    return re.findall(r"[\w']+", re.sub(r"\[[^\]]*\]", " ", text).lower())


def again(heard, said):
    """Whether it begins with the last sentence they heard: its first three words, or all of a shorter one."""
    last = plain(re.split(r"(?<=[.!?])\s", heard)[-1])[:3]
    return any(plain(said)[at:at + len(last)] == last for at in range(4))


def main(out):
    first = every.kept()["first"]
    if out == "dry":
        assert again("Sure. I noticed it on", "[feel calm] I noticed it on Monday.") and not again("Sure. I noticed it on", "a day you can fill in.")
        assert BLANK.search("on [day].") and not BLANK.search("[feel calm] [nod] Okay.")
        return print(NOTE.format(GAPS[0][2], GAPS[0][1]), "\n", len(WILD) + 2 * len(GAPS), "calls")
    lane, left, new, twice, of = every.Lane(), 0, 0, 0, 0
    with open(out, "w", encoding="utf-8") as file:
        def note(**row):
            print(json.dumps(row, ensure_ascii=False), flush=True)
            file.write(json.dumps(row, ensure_ascii=False) + "\n")
        for asked in WILD:
            if answer := lane.ask(every.with_line(first, asked), first["tools"]):
                gaps = [one[0] for one in BLANK.finditer(answer[0])]
                left += bool(gaps)
                note(what="wild", asked=asked, gaps=gaps, said=answer[0], calls=answer[1])
        for _ in range(2):
            for asked, heard, blank in GAPS:
                told = [*every.with_line(first, asked), {"role": "assistant", "content": heard}, {"role": "user", "content": NOTE.format(blank, heard)}]
                if answer := lane.ask(told, first["tools"]):
                    of, gap, repeats = of + 1, bool(BLANK.search(answer[0])), again(heard, answer[0])
                    new, twice = new + gap, twice + repeats
                    note(what="gap", heard=heard, blank=blank, new_gap=gap, again=repeats, said=answer[0], calls=answer[1])
    print(f"wild: {left} of {len(WILD)} left a gap · gap, of {of}: no new one {of - new} (22), not said again {of - twice} (22)", dict(lane.used))


if __name__ == "__main__":
    main(sys.argv[1]) if len(sys.argv) == 2 else sys.exit(__doc__)
