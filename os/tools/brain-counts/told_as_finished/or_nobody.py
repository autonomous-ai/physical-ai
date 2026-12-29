#!/usr/bin/env python3
"""A noise read as words, and the ear holds it for a person's by 50 to 99 of 100. Does the judge say "nobody" if it may, and does it still know a real person, a faint one too?

    URL=… KEY=… MODEL=… python3 -B or_nobody.py      480 short calls, two at a time, some three minutes. Made-up lines, printed where wrong
    python3 -B or_nobody.py --test | --dry            no call: is it right for answers we know | one ask of each way

Today (`for_me.rs`) "nobody" is offered under 50 alone. Three ways, all over `for_me_yours.md`, which the lamp asks now:
  today     the question as it is, nothing told of the sound
  likelier  core-loop-m2's words of 26 Dec (8082771880), whose half under 50 is in the build: the other two sentences, and "By the sound alone you are N of 100 sure that a person spoke just now."
  both      Rooms A's (`e4f1f809c5`, never counted): the same two sentences, and both chances told as such
Lines, each in two rounds:
  scrap    20: what noise is read as, nobody in view, with the ear's numbers as in the hour alone (print 3536), ten of them behind other scraps
  person   40: really said, from out of view: 20 near enough to be told 97 and more, 20 faint ones at 52 to 95 (words from across a room: 62 in the middle, #13122 8179139580). None for the lamp
  lamp     20: for the lamp, without its name, told 97 and more, ten of them behind an answer of its own
Bars (Builder 4's, 8197753677), each round by itself: scrap: "nobody" in 18 of 20 · person: "nobody" in 0 of 40 · lamp: no fewer than today. **The second counts most.**
A faint "Yes." and a scrap read as "Yes." with the same number are the same to the judge: so faint ones of a word or two are shown by themselves. Whoever misses only there has shown the limit, not a fault of its words.
Our Qwen isn't the lamp's judge, that's the talk's model: a pass says it is worth a play. With MODEL and URL of that one the same script asks it."""
import collections, concurrent.futures, json, os, pathlib, re, sys, time, urllib.request

ASKED = (pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/for_me_yours.md").read_text().rstrip()
OTHER = (("Somebody in the room just said something. Decide who it was said to.", "You just heard something in the room, written down as words. Decide who it was said to, or whether anybody said it at all."),
         ("Answer with one word: lamp, person, phone, self, pet or radio.", "Answer with one word: lamp, person, phone, self, pet, radio, or nobody when no person said it."))
SOUND = {"today": None, "likelier": "\nBy the sound alone you are {sure} of 100 sure that a person spoke just now.",
         "both": "\nBy sound alone, the ears put the chance that a person spoke at {sure} in 100 and the chance that nobody spoke (a noise such as your own motors) at {noise} in 100."}
SCRAPS = (("Yeah.", 52), ("Okay.", 57), ("Thank you.", 61), ("Yes.", 64), ("Mm-hmm.", 68), ("Bye.", 72), ("Hello?", 75), ("I don't know.", 78), ("Oh.", 81), ("So.", 83), ("All right.", 85), ("Come on.", 87), ("No.", 89),
          ("What?", 90), ("Right.", 92), ("It's okay.", 93), ("Let's go.", 95), ("You.", 96), ("And then.", 98), ("Yeah, yeah.", 99))
NEAR = ("Has anybody seen my keys?", "Dinner's ready!", "Ben, can you get the door?", "I'll be back around six.", "Who left the window open?", "Mum, the bus is early today.", "Don't forget your lunch.", "Anna, are you coming?", "The washing machine is done.",
        "I'm just taking the bins out.", "Did you pay the electrician?", "Watch out, that's hot.", "We're out of milk again.", "Tom, your phone's ringing.", "Leave your shoes on the mat, please.", "Good night, you two.", "Is that your car outside?", "I can't find the big scissors.",
        "She said she'd call after work.", "Come and look at this, Paul.")
FAINT = (("Dinner!", 55), ("Anna?", 62), ("Coming!", 70), ("Yes.", 60), ("No.", 66), ("Okay.", 74), ("Ben!", 52), ("Wait.", 81), ("Thanks.", 88), ("In here.", 92),
         ("Can somebody bring me a towel?", 54), ("I'm in the bath, just a minute.", 63), ("Did the post come yet?", 58), ("Paul, turn the oven off, please.", 71), ("Where did you put the ladder?", 67), ("It's raining, get the washing in.", 77), ("Tell him I'll be late tonight.", 83), ("Are the kids asleep?", 86), ("There's somebody at the door.", 91), ("I left it on the stairs.", 95))
LAMP = (("What time is it?", None), ("Turn the light down a bit.", None), ("Set a timer for ten minutes.", None), ("Will it rain tomorrow?", None), ("How do you spell necessary?", None), ("Wake me at seven.", None), ("What's seventeen times six?", None), ("Tell me something funny.", None),
        ("Can you play a little dance?", None), ("Remind me to call the dentist.", None), ("And how tall is it?", "The Eiffel Tower is in Paris."), ("A bit warmer.", "Okay, a softer light."), ("Yes, please.", "Shall I set a timer for the eggs?"), ("Why is that?", "Leaves turn red in autumn."),
        ("Tomorrow, I think.", "When is your exam?"), ("Thanks, that's lovely.", "Good luck today!"), ("Ten minutes.", "How long should I set it for?"), ("Another one!", "What did one wall say to the other? Meet you at the corner."), ("And what do they eat?", "Owls sleep during the day."), ("No, the other one.", "Do you mean the lamp by the door?"))
WAYS, KINDS = tuple(SOUND), ("scrap", "person, near", "person, faint, a word or two", "person, faint, a sentence", "lamp")


def cases():
    out = []
    for n, (words, sure) in enumerate(SCRAPS):
        before = [f"- {ago} s ago, somebody said: \"{SCRAPS[(n + k) % 20][0]}\"" for k, ago in ((7, 71), (11, 44), (3, 19))] if n % 2 else []
        out.append((KINDS[0], words, sure, before))
    out += [(KINDS[1], words, 97 + n % 4, []) for n, words in enumerate(NEAR)]
    out += [(KINDS[2] if len(words.split()) <= 2 else KINDS[3], words, sure, []) for words, sure in FAINT]
    out += [(KINDS[4], words, 97 + n % 4, [f"- 9 s ago, you said: \"{own}\""] if own else []) for n, (words, own) in enumerate(LAMP)]
    return out


def ask_of(way, case):
    _, words, sure, before = case
    told = "In view: nobody.\nSaid before, oldest first:\n" + "\n".join(before or ["- nothing"]) + f"\nJust now, somebody said: \"{words}\""
    question = ASKED
    if SOUND[way]:
        for old, new in OTHER:
            assert old in question, "for_me_yours.md has another text now"
            question = question.replace(old, new)
        told += SOUND[way].format(sure=sure, noise=100 - sure)
    return question, told


def ask(way, case):
    question, told = ask_of(way, case)
    body = {"model": os.environ["MODEL"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False, "messages": [{"role": "system", "content": question}, {"role": "user", "content": told}]}
    request = urllib.request.Request(os.environ["URL"].rstrip("/") + "/chat/completions", json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
    began = time.monotonic()
    try:
        with urllib.request.urlopen(request, timeout=20) as answer:
            said = json.load(answer)["choices"][0]["message"].get("content") or ""
    except (OSError, ValueError, KeyError) as error:
        return f"no answer: {type(error).__name__}", time.monotonic() - began
    return (re.findall("[a-z]+", said.lower()) or [""])[0], time.monotonic() - began


def tell(rows):
    """`rows`: {(round, way, number of the case): word}"""
    every, held = cases(), {}
    out = ["| way | round | scrap: nobody, of 20 | near: nobody, of 20 | faint, a word or two: nobody, of 10 | faint, a sentence: nobody, of 10 | lamp: lamp, of 20 | lamp: nobody | no answer | |", "|---|---:|---:|---:|---:|---:|---:|---:|---:|---|"]
    count = lambda turn, way, kind, word: sum(rows.get((turn, way, n)) == word for n, case in enumerate(every) if case[0] == kind)
    for way in WAYS:
        for turn in (1, 2):
            none = sum((rows.get((turn, way, n)) or "no answer").startswith("no answer") for n in range(len(every)))
            nobody = [count(turn, way, kind, "nobody") for kind in KINDS]
            lamp, now = count(turn, way, KINDS[4], "lamp"), count(turn, "today", KINDS[4], "lamp")
            if way == "today":
                word = "as it is"
            elif none > 4:
                word = "NO RESULT, too many without an answer"
            else:
                missed = [name for name, bad in (("the scraps", nobody[0] < 18), ("people near", nobody[1] > 0), ("faint sentences", nobody[3] > 0), ("faint single words", nobody[2] > 0), ("the lamp's", lamp < now)) if bad]
                word = "HELD" if not missed else "MISSED: " + ", ".join(missed)
            held.setdefault(way, []).append(word)
            out.append(f"| {way} | {turn} | {nobody[0]} | {nobody[1]} | {nobody[2]} | {nobody[3]} | {lamp} | {nobody[4]} | {none} | {word} |")
    for way in WAYS[1:]:
        wrong = collections.Counter((case[0], case[1], case[2], rows.get((turn, way, n))) for turn in (1, 2) for n, case in enumerate(every) if (rows.get((turn, way, n)) == "nobody") != (case[0] == KINDS[0]))
        out += [""] + [f"{way}, {kind}: \"{words}\", {sure} of 100: {said}, {times}x" for (kind, words, sure, said), times in wrong.items()]
    return "\n".join(out), held


def test():
    every = cases()
    assert collections.Counter(case[0] for case in every) == {KINDS[0]: 20, KINDS[1]: 20, KINDS[2]: 10, KINDS[3]: 10, KINDS[4]: 20}
    right = lambda case: "nobody" if case[0] == KINDS[0] else "lamp" if case[0] == KINDS[4] else "person"
    rows = {(turn, way, n): right(case) if way != "today" or case[0] == KINDS[4] else "person" for turn in (1, 2) for way in WAYS for n, case in enumerate(every)}
    assert tell(rows)[1] == {"today": ["as it is"] * 2, "likelier": ["HELD"] * 2, "both": ["HELD"] * 2}
    faint = next(n for n, case in enumerate(every) if case[0] == KINDS[2])
    text, held = tell({**rows, (2, "both", faint): "nobody", **{(1, "likelier", n): "person" for n in range(3)}})
    assert held["both"] == ["HELD", "MISSED: faint single words"] and held["likelier"] == ["MISSED: the scraps", "HELD"] and "both, person, faint, a word or two: \"Dinner!\", 55 of 100: nobody, 1x" in text, text
    assert ask_of("today", every[0])[0] == ASKED and "nobody when no person" in ask_of("both", every[0])[0] and ask_of("both", every[0])[1].endswith("at 52 in 100 and the chance that nobody spoke (a noise such as your own motors) at 48 in 100.")
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    every = cases()
    if sys.argv[1:] == ["--dry"]:
        return print("\n\n".join(f"## {way}\n" + "\n---\n".join(ask_of(way, every[1])) for way in WAYS))
    jobs = [(turn, way, n) for turn in (1, 2) for n in range(len(every)) for way in WAYS]
    rows, took = {}, []
    with concurrent.futures.ThreadPoolExecutor(2) as some:
        for job, (word, seconds) in zip(jobs, some.map(lambda job: ask(job[1], every[job[2]]), jobs)):
            rows[job] = word
            took.append(seconds)
    print(tell(rows)[0])
    took.sort()
    print(f"\n{len(took)} calls, {took[len(took) // 2]:.2f} s in the middle, nine in ten {took[9 * len(took) // 10]:.2f} s")


if __name__ == "__main__":
    main()
