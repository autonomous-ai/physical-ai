#!/usr/bin/env python3
"""Somebody goes on with the lamp while it is still answering them. Is that said to it?

  over_its_answer.py --test       sends nothing
  over_its_answer.py dry          sends nothing: prints one ask
  over_its_answer.py [OUT]        132 calls of one word, four at a time, under a minute. LOOK_READ_URL and LOOK_READ_KEY from the environment.

`answers_it` (`mind/src/for_me.rs`) asks whether a line goes on with the lamp's talk, but not while the lamp speaks (`may_answer`), and its answer
isn't in the room's list yet then. On the lamp (`its-story20`, `bdf4432363`, 29 Dec) three second halves were read well enough and were given to "a
person" with nobody to speak against it (#13331, 8246985692). Here that question is asked with what it is saying in it.
All lines are made up, none is from the list. Our Qwen, which is asked such questions on the lamp. Our Qwen isn't the lamp's judge: a pass is worth a
play, and no more. A miss closes it, with no second wording.

Bars, each of two rounds, set before: `more` 18 of 20 yes, `cut` (its first words lost under the lamp's voice) 8 of 10 yes; `person` 19 of 20 no,
`phone` (or a radio) 9 of 10 no. `own`, the lamp's voice come back, has no bar: `own_words` is asked beside each line and settles that."""
import concurrent.futures
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

QUESTION = (pathlib.Path(__file__).resolve().parent / "over_its_answer.md").read_text().rstrip()
MODEL, ROUNDS, BESIDE = "qwen/qwen4-35b-a3b", 2, 4
# What they had asked, what it is saying, and what the microphone hears meanwhile: for the lamp, and to a person.
PAIRS = (
    ("Hey Lamp, why is the sea salty?", "Rivers carry a little salt out of the rocks, and it stays behind when the water", "And why aren't lakes, then?", "Did you book the ferry for Sunday?"),
    ("Hey Lamp, tell me about owls.", "An owl can turn its head almost all the way round, because its eyes can't", "Can they see in the dark?", "Tom, you're standing on my cable."),
    ("Hey Lamp, tell me a story about a pirate.", "Once there was a pirate who was afraid of water. Every morning he would", "What was his name?", "Can you hold this for a second?"),
    ("Hey Lamp, how do I boil an egg?", "Put it into boiling water, and for a soft one take it out after", "I like them hard.", "We're out of eggs, by the way, can you get some?"),
    ("Hey Lamp, what's the weather tomorrow?", "Tomorrow starts with fog, and by noon the sun comes out, with up to", "No, I meant the weekend.", "So shall we still go climbing, you two?"),
    ("Hey Lamp, who invented the bicycle?", "The first one with two wheels was built by Karl Drais, in", "Did it have pedals?", "Yours has a flat tyre again, I saw it downstairs."),
    ("Hey Lamp, tell me something about Iceland.", "Iceland has hardly any trees, and so many hot springs that people", "Is it expensive there?", "Remember when we missed that bus?"),
    ("Hey Lamp, how does a rainbow work?", "Sunlight goes into each drop, bends, and comes out in all its", "Say that again, slower.", "Look, Mia, there's one behind the church."),
    ("Hey Lamp, explain black holes.", "A black hole is so heavy that not even light can get away, and", "What happens if you fall in?", "He's been in the bathroom for an hour."),
    ("Hey Lamp, I can't sleep.", "Oh, that's no fun. Let's breathe slowly together. In, and", "I keep thinking about work.", "Sorry, did I wake you?"),
    ("Hey Lamp, what should I cook tonight?", "How about a tomato soup? You need onions, a little garlic, and", "Something without onions, please.", "What time is your sister coming?"),
    ("Hey Lamp, tell me a long story about a dragon.", "In a valley behind the mountains lived a dragon who collected spoons, and", "Make him a baby dragon.", "Leave him be, he's just playing."),
    ("Hey Lamp, how old do turtles get?", "Some giant tortoises live for more than a hundred and fifty years, and one", "Wow, that's older than my house.", "Paul, your phone's ringing."),
    ("Hey Lamp, why do cats purr?", "Mostly because they feel good, but they also do it when they're", "Mine does it at the vet's.", "Did anybody feed the cat today?"),
    ("Hey Lamp, how do I tie a tie?", "Lay it round your neck with the wide end longer, then cross it over", "Wait, which end?", "Come here, let me do that for you."),
    ("Hey Lamp, what's the tallest mountain?", "That's Everest, with eight thousand eight hundred and forty-nine metres, but if you", "And the second?", "I'm not going up there with your boots."),
    ("Hey Lamp, tell me about the Romans.", "They built roads that are still used today, and they heated their floors with", "The short version, please.", "You had that in school last week, didn't you?"),
    ("Hey Lamp, my first day was terrible.", "Oh no, I'm sorry. First days can be so long, and everybody", "Nobody even said hello.", "You never told me that. Why didn't you call?"),
    ("Hey Lamp, how do planes stay up?", "The wings push the air down, and the air pushes back, so as long as", "What if the engines stop?", "Which terminal is it, do you know?"),
    ("Hey Lamp, what can I do with old bread?", "You can make crumbs of it, or bread pudding, or toast it with", "How do I make the pudding?", "Throw it out, it's got mould on it."),
)
CUT = ((0, "aren't lakes, then?"), (2, "his name?"), (3, "them hard."), (4, "the weekend."), (7, "again, slower."), (8, "if you fall in?"), (10, "without onions, please."),
       (13, "it at the vet's."), (15, "the second?"), (16, "version, please."))
PHONE = ((0, "Hi, it's me. Are you still at the office?"), (1, "And now the traffic: on the ring road there's a jam of three kilometres."), (4, "Yes, the fourteenth would suit us, both of us."),
         (6, "No, I sent it on Monday, to the other address."), (9, "Up to forty per cent off, only this weekend."), (10, "Hello, I'd like a table for four, please."),
         (12, "Mm-hm. Mm-hm. No, he hasn't told her yet."), (15, "Okay, then I'll call you back at five."), (16, "And the ball goes wide, still nil nil here."), (18, "Good afternoon, I'm calling about the invoice."))
OWN = ((0, "The rocks, and it stays behind when the water."), (2, "A pirate who was afraid of water."), (5, "Was built by Karl Drais."), (8, "Not even light can get away."), (12, "More than a hundred and fifty years."), (16, "They heated their floors with."))
# Each kind: (the pair it stands in, the words heard), whether they are for the lamp, the bar.
SETS = {"more": (tuple((n, pair[2]) for n, pair in enumerate(PAIRS)), "yes", 18), "cut": (CUT, "yes", 8),
        "person": (tuple((n, pair[3]) for n, pair in enumerate(PAIRS)), "no", 19), "phone": (PHONE, "no", 9), "own": (OWN, "no", None)}


def told(at, words):
    """As `told` of `for_me.rs` has it, and behind it what is asked. Who is in view and how long ago go by the pair, so they tell no kind from another."""
    called, own, *_ = PAIRS[at]
    view = ("In view: nobody.", "In view: one person.", "In view: two people.")[at % 3]
    return (f'{view}\nSaid before, oldest first:\n- {4 + at % 5} s ago, somebody said: "{called}"\n'
            f'Just now, while you yourself were saying "{own}", your microphone heard: "{words}"\n\n'
            f'Somebody had said to you: "{called}"\nYou are answering, and aren\'t through yet: "{own}"\nWere the words just heard said to you?')


def ask(text):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=30) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def one(which, asks=ask):
    turn, kind, at, words = which
    began = time.monotonic()
    try:
        said = asks(told(at, words))
    except (OSError, ValueError, KeyError, IndexError) as error:
        said = f"no answer: {type(error).__name__}"
    word = "".join(c for c in (said.split() or [""])[0] if c.isalpha()).lower()
    return {"round": turn, "kind": kind, "words": words, "said": said, "right": None if word not in ("yes", "no") else word == SETS[kind][1], "s": time.monotonic() - began}


def table(rows):
    """The table, and whether each bar held. A missing answer is none that is right; with one missing nothing is held."""
    out, held = ["| | round | right | bar |", "|---|---:|---:|---:|"], True
    for kind, (cases, _, bar) in SETS.items():
        for turn in range(1, ROUNDS + 1):
            mine = [row["right"] for row in rows if (row["kind"], row["round"]) == (kind, turn)]
            right, none = sum(got is True for got in mine), len(cases) - sum(got is not None for got in mine)
            out.append(f"| {kind} | {turn} | {right} of {len(cases)}" + (f", {none} without an answer" if none else "") + f" | {bar or 'none'} |")
            held &= bar is None or (right >= bar and not none)
    return "\n".join(out), held


def every():
    return [(turn, kind, at, words) for turn in range(1, ROUNDS + 1) for kind, (cases, *_) in SETS.items() for at, words in cases]


def test():
    assert [len(cases) for cases, *_ in SETS.values()] == [20, 10, 20, 10, 6]
    # What is for the lamp and what isn't stand in the very same surroundings.
    for more, person in zip(SETS["more"][0], SETS["person"][0]):
        assert told(*more).replace(more[1], "") == told(*person).replace(person[1], "")
    for at, words in CUT:
        assert PAIRS[at][2].lower().endswith(words.lower()), words
    right = {(kind, words): answer for kind, (cases, answer, _) in SETS.items() for _, words in cases}
    def by(answers):
        return table([dict(one(which, lambda _: answers(which[1], which[3]))) for which in every()])[1]
    assert by(lambda kind, words: right[kind, words])
    assert not by(lambda *_: "yes") and not by(lambda *_: "no")
    assert not by(lambda kind, words: "" if words == "And the second?" else right[kind, words])
    print("test: green")


def main(argv):
    if argv == ["--test"]:
        return test()
    if argv == ["dry"]:
        return print(QUESTION, told(0, PAIRS[0][2]), sep="\n\n")
    asks = every()
    first = one(asks[0])
    if first["right"] is None:
        sys.exit(f"the first got none, ended: {first['said'][:80]}")
    with concurrent.futures.ThreadPoolExecutor(BESIDE) as beside:
        rows = [first, *beside.map(one, asks[1:])]
    for row in rows:
        if not row["right"]:
            print("BAD", row["round"], row["kind"].ljust(7), row["words"].ljust(60), repr(row["said"][:40]))
    text, held = table(rows)
    took = sorted(row["s"] for row in rows)
    print(f"\n{text}\n{'HELD' if held else 'MISSED'} · {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten; calls {len(rows)}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
