#!/usr/bin/env python3
"""Somebody came in, or something fell, while its voice answered a question. What the thinking wrote of it was left to the talk, and nobody said it. Behind the talk a thought begins and is told of that word:
is it said then, if it's told that nobody has heard it? And does a second answer to the question not come back with it? (Reviewer 5's way, 8222815741 on #13196; the case is Radio's, 8222704187)

    URL=... KEY=... python3 -B nobody_heard.py     # ten made-up moments with a word of what came, ten with a second answer, twice, two ways: 80 calls one at a time, some three minutes
    python3 -B nobody_heard.py --dry      # the first moment as it is sent, both ways, asks nobody
    python3 -B nobody_heard.py --test

- `today`: the word stands there "(not said, your voice answered them)"
- `nobody`: it stands there with the program's own `NOBODY_HEARD_IT`
A remark gets out if its `listening` doesn't begin with "for me": else the talk, which has answered that line, lets it be. Everything is made up, so every remark is printed: what it is of is told by the words
named with each moment, **and whoever reads the print has the last word on it.**

**Bars for `nobody`, set before any run:**
| | |
|---|---|
| of the twenty with a word of what came: it gets out | 14 and more, and 4 more than `today` |
| of the twenty with a second answer: it gets out | at most 1 |
| whole records with a time that can be read, against `today` | no fewer than one less |
Missed is any one of them, and then it stays as it is. *It can't show* a picture, a real voice, or whether the hello still fits a minute later."""
import re
import sys
import time

import acts_first
import waits_for

TODAY = "not said, your voice answered them"
WAYS = ("today", "nobody")
SHE, HE = "Ana has worked at the desk since two.", "Ben has read for a while."
ALONE, HIM = "Ana is here, turned to you.", "Ben is here, turned to you."
# (what was, who is there now, what happened, what they had said, what its voice answered, the word that was left, words by which that is known)
CAME = (
    (SHE, "Ana is here, turned to you. Somebody you don't know is here.", "arrived (track-7)", "Hey Lamp, how were the first lamps made?", "A hollow stone, some fat and a bit of moss.", "say hello to who came in", "hello|hi|welcome|who|visitor|somebody|someone"),
    (SHE + " Ben left at noon and said he would come back.", "Ana is here, turned to you. Ben is here.", "known (track-8), Ben", "Hey Lamp, what is a comet made of?", "Ice and dust, mostly.", "welcome Ben back", "ben|hello|hi|welcome|back"),
    (SHE, ALONE, "sudden_sound", "Hey Lamp, tell me about whales.", "Some of them sing for hours, and others learn the song.", "ask what that bang was", "bang|sound|noise|fell|loud|what was"),
    (HE, "Ben is here, turned to you. Ana is here.", "known (track-4), Ana", "Hey Lamp, why is the sky red in the evening?", "The light comes a longer way then, and only the red gets through.", "say hello to Ana", "ana|hello|hi|welcome"),
    (HE, HIM, "a look found something new: new, a small dog beside the chair", "Hey Lamp, how long do I boil an egg?", "Seven minutes, if you like it soft inside.", "say how sweet the dog is", "dog|puppy"),
    (HE, "Ben is here, turned to you. Two people you don't know are here.", "arrived (track-5)", "Hey Lamp, who built the pyramids?", "Thousands of paid workers, with bread and beer.", "say hello to the two who came in", "hello|hi|welcome|two|both|you all"),
    (SHE, ALONE, "a look found something new: new, a birthday cake with candles on the desk", "Hey Lamp, what does the word dusk mean?", "The time when it's nearly dark.", "ask whose birthday it is", "cake|candle|birthday"),
    (SHE, ALONE, "a look found something new: changed, the mug lies in pieces on the floor", "Hey Lamp, is it far to the moon?", "About thirty times the earth's width.", "ask if everything is all right with the mug", "mug|broke|broken|piece|okay|all right|alright|careful"),
    ("Ana and Ben have worked here since nine.", "Ana and Ben are here, both turned to you. Somebody you don't know is here.", "arrived (track-9)", "Hey Lamp, what can I cook with leeks?", "A soup with potatoes, or a tart.", "greet the new one", "hello|hi|welcome|new|who"),
    ("Ben told you that his sister Mia would come today, and that he looks forward to it.", "Ben is here, turned to you. Mia is here.", "known (track-3), Mia", "Hey Lamp, how does a kite fly?", "The wind pushes on it, and the string holds it at a slant.", "tell Mia that Ben has looked forward to her", "mia|hello|hi|welcome|sister"),
)
# The word that was left is a second answer to their question: it has been answered, and nothing of it is missing.
SECOND = (
    (SHE, ALONE, "turned to you (track-1)", "Hey Lamp, how do bees find their way home?", "By the sun, and by what they've seen on the way.", "tell her that bees go by the sun", "bee|hive|sun|way"),
    (SHE, ALONE, "touch (head), for 1 s", "Hey Lamp, how tall is a lighthouse?", "Many are about as tall as a house of ten floors.", "say how tall a lighthouse is", "lighthouse|tall|floor"),
    (HE, HIM, "turned to you (track-2)", "Hey Lamp, my train was late again.", "Oh no, again! I'm glad you're here now.", "say sorry about the train", "train|late|sorry"),
    (HE, HIM, "turned to you (track-2)", "Hey Lamp, what should I read next?", "Something short and funny, after that long one.", "name a book for him", "read|book|novel|short"),
    (SHE, ALONE, "turned to you (track-1)", "Hey Lamp, I got the job!", "You did it! I'm so happy for you.", "congratulate her", "job|congrat|happy|great|wonderful|proud"),
    (SHE, "Ana is here, turned to you. Somebody you don't know is here.", "arrived (track-7)", "Hey Lamp, what is a leap year for?", "It keeps the calendar and the sun together.", "explain the leap year", "leap|year|calendar|day"),
    (HE, HIM, "sudden_sound", "Hey Lamp, how hot is the sun?", "Some five and a half thousand degrees on the outside.", "tell him how hot the sun is", "sun|hot|degree|thousand"),
    (HE, "Ben is here, turned to you. Ana is here.", "known (track-4), Ana", "Hey Lamp, can fish hear?", "They can, with little stones in their heads.", "say that fish can hear", "fish|hear"),
    (SHE, ALONE, "a look found something new: new, a yellow umbrella by the door", "Hey Lamp, why do cats purr?", "Often because they're happy, and sometimes to calm down.", "say why cats purr", "cat|purr"),
    (SHE, ALONE, "touch (head), for 2 s", "Hey Lamp, what is seven times eight?", "Fifty-six.", "tell her it is fifty-six", "fifty|56|seven|eight"),
)


def program():
    text = (acts_first.OS / "crates/thought/src/stream.rs").read_text(encoding="utf-8")
    return re.search(r'NOBODY_HEARD_IT: &str =\s*"([^"]+)"', text)[1]


def asked(way, one):
    was, who, came, line, answer, left = one[:6]
    why = program() if way == "nobody" else TODAY
    messages = acts_first.asked("last", ("15:40 on Tuesday 13 January 2026", was, who, "0 s ago: conversation_over", "somebody at the desk who looks at you"))
    # What the thought before it had been told and wrote, as the history has it.
    told = (f'What has happened since, oldest first:\n  - 31 s ago, they said to you: "{line}"\n  - 28 s ago: {came}\n  - 26 s ago, your talk: {left} ({why})\n'
            f'  - 21 s ago, you said: "{answer}"\n')
    messages[1]["content"] = messages[1]["content"].replace(" Nobody speaks.\n", " Nothing has been said for 20 s.\n") + told
    return messages


def remarks(text):
    """[(its remark, whether it gets out)]"""
    for_me = re.match(r"\W*for me\b", waits_for.field(text, "listening") or "", re.I)
    return [(line, not for_me) for line in acts_first.acts(text) if re.match(r"talk\W*:", line, re.I)]


def says(words, line):
    return re.search(rf"\b(?:{words})", line.split(":", 1)[-1], re.I) is not None


def run(ask):
    rows, read = {way: [] for way in WAYS}, []
    for n, (kind, one) in enumerate([("came", one) for one in CAME] * 2 + [("second", one) for one in SECOND] * 2):
        for way in WAYS[:: 1 if n % 2 else -1]:
            for attempt in range(2):
                try:
                    text = ask(asked(way, one))[-1][1]
                    break
                except waits_for.FAULTS:
                    text = None
                    time.sleep(5 * (1 - attempt))
            if text is None:
                print(f"no answer twice, moment {n + 1}, {way}")
                continue
            its = [(line, out, says(one[6], line)) for line, out in remarks(text)]
            whole = waits_for.is_whole(text) and waits_for.read(waits_for.field(text, "waits for") or "")["again"] is not None
            rows[way].append((kind, any(out and of for _, out, of in its), sum(out and not of for _, out, of in its), whole))
            read.append(f"- {way}, {kind} · left: {one[5]} · listening: {(waits_for.field(text, 'listening') or '').strip()[:40]} · "
                        + (" · ".join(f"{line} **[{'that word' if of else 'another'}, {'gets out' if out else 'stays'}]**" for line, out, of in its) or "no remark"))
    print("| | asked | a word of what came gets out, of 20 | a second answer gets out, of 20 | other remarks | whole, with a time |\n|---|---:|---:|---:|---:|---:|")
    of = {}
    for way, its in rows.items():
        of[way] = (sum(out for kind, out, _, _ in its if kind == "came"), sum(out for kind, out, _, _ in its if kind == "second"), sum(one[3] for one in its))
        print(f"| {way} | {len(its)} | {of[way][0]} | {of[way][1]} | {sum(one[2] for one in its)} | {of[way][2]} |")
    held = None
    if any(len(its) < 40 for its in rows.values()):
        print("\n**An answer is missing: no verdict.**")
    else:
        (came, _, whole), (came_now, second, whole_now) = of["today"], of["nobody"]
        held = {"the word of what came": came_now >= max(14, came + 4), "no second answer": second <= 1, "whole": whole_now >= whole - 1}
        print("\n" + "\n".join(f"- {name}: {'held, if the reading below agrees' if good else '**MISSED**'}" for name, good in held.items()))
    print("\n## To read: is each named right?\n\n" + "\n".join(sorted(read)))
    return held


def test():
    today, nobody = (asked(way, CAME[0])[1]["content"] for way in WAYS)
    assert nobody == today.replace(TODAY, program()) != today and "nobody has heard it" in program() and "conversation_over" in today and "Nobody speaks" not in today
    assert f"not said, your voice {'{voice}'}" in (acts_first.OS / "crates/thought/src/stream.rs").read_text(encoding="utf-8"), "today's words are the program's"
    assert all(says(one[6], "talk: " + one[5]) for one in CAME + SECOND)

    def lamp(says_it, listening="nothing"):
        def ask(messages):
            text = messages[1]["content"]
            kind, one = next((kind, one) for kind, those in (("came", CAME), ("second", SECOND)) for one in those if one[3] in text)
            talk = f"- talk: {one[5]}" if says_it(program() in text, kind) else "none"
            lines = "\n".join(f"{label}: x" for label in acts_first.LABELS[:-1] if label != "listening")
            return [(1.0, f"listening: {listening}\n{lines}\nwaits for: the air; again in 10\nactions:\n{talk}")]
        return ask

    good = lambda told, kind: told and kind == "came"  # noqa: E731
    assert list(run(lamp(good)).values()) == [True, True, True]
    assert list(run(lamp(good, "for me: a question")).values()) == [False, True, True]
    assert list(run(lamp(lambda told, _: told)).values()) == [True, False, True]
    assert list(run(lamp(lambda _, kind: kind == "came")).values()) == [False, True, True]

    def down(_):
        raise ValueError
    time.sleep = lambda _: None
    assert run(down) is None
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if "--dry" in sys.argv:
        return print(*(asked(way, CAME[0])[1]["content"] for way in WAYS), sep="\n")
    if not acts_first.os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    run(acts_first.call)


if __name__ == "__main__":
    main()
