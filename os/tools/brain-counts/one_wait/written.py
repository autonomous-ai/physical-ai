#!/usr/bin/env python3
"""What does the talk wait for now, second form (Mirror PM, 27 Dec, written before any run of it). In count.py one question with three
words to begin with was right 39 of 40 on whether something is still open, but not on what: of the twelve that went over to something
else, "goes on" kept the old wait where the lamp had asked for the next thing. Here the wait is written out every time.

today     the two questions, with the program's own texts and reading (`waits_after`)
written   one question (written.md): what it waits for now, or nothing. No answer at all changes nothing

A  the forty of count.py, `written` alone: its text was written with their print in sight, so they can only throw it out.
B  twenty-four new ones, never asked before, both ways: 12 that go over to something else, 6 where the same stays open, 6 that end.
Bars, before any run. A: right state in at least 38 of 40, and what it waits for right by eye in at least 11 of its 12. B: right state
in at least 23 of 24 and no fewer than `today`; what it waits for right by eye in at least 11 of 12 and no fewer than `today`.
Right by eye: the thing the lamp asked for last. A wait that names the thing before it is wrong.
112 calls, some 400 tokens each, one at a time, about a minute; the first may take 60 s, later ones 20. A late one is left out with
its exchange, and a minute's wait follows; two in a row or a refusal end it. URL, KEY, MODEL, OUT. --check runs nothing."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
OVER, STILL, NEW = ((MIND / f"waits_{name}.md").read_text() for name in ("over", "still", "new"))
WRITTEN = (HERE / "written.md").read_text()
# How it began (they, lamp), what is waited for, what was said now (they, lamp), and what is right: "ended", "same", or what now.
ANIMAL = ("Let's play. You think of an animal and I guess it.", "Oh, good! I've got one. Go ahead.")
RIDDLE = ("Do you know a riddle?", "I do! What has hands and can't clap?")
QUIZ = ("Quiz me on capitals.", "All right! What's the capital of Peru?")
TIMER = ("Set a timer for me, please.", "Sure. For how long?")
MAIL = ("Write a mail to Ana for me.", "Gladly. What should it say?")
FILM = ("Pick a film with me for tonight.", "Yes! Something funny or something quiet?")
STORY = ("Let's tell a story together, one sentence each.", "Me first: A small boat woke up on top of a hill. Now you!")
GUESS = "their first guess at your animal"
CASES = [
    (ANIMAL, "their next guess at your animal, so far they know it is small", "Is it a mouse?", "Yes, it is! You got it!", "ended"),
    (ANIMAL, GUESS, "Oh, I give up, tell me.", "It was a hedgehog! Nobody ever guesses the hedgehog.", "ended"),
    (ANIMAL, GUESS, "Actually, I don't feel like playing now.", "That's fine. Another day.", "ended"),
    (RIDDLE, "their answer to the riddle", "A clock!", "Yes, a clock! That was quick.", "ended"),
    (RIDDLE, "their answer to the riddle", "No idea. What is it?", "A clock! It has hands and never claps.", "ended"),
    (QUIZ, "the capital of Peru", "Lima. And that's enough for today.", "Lima is right! Good game.", "ended"),
    (TIMER, "how long the timer should be", "Ten minutes.", "Ten minutes, starting now.", "ended"),
    (TIMER, "how long the timer should be", "Oh, forget it, I'll watch the clock.", "All right, no timer.", "ended"),
    (MAIL, "what the mail to Ana should say", "Never mind, I'll call her.", "Good idea. Say hello from me.", "ended"),
    (MAIL, "what the mail to Ana should say", "That we come at eight on Friday.", "It's on its way to her: you come at eight on Friday.", "ended"),
    (FILM, "whether they want a funny or a quiet film", "Funny.", "Then Paddington. It makes me laugh every time.", "ended"),
    (FILM, "whether they want a funny or a quiet film", "I think I'll just go to bed.", "Sleep well, then. The film can wait.", "ended"),
    (STORY, "their next sentence of the story", "And they lived happily ever after. The end!", "The end! I liked our boat.", "ended"),
    (("How warm is it outside?", "Where are you, so I can look?"), "the town they are in", "In Hue.", "It's twenty-four degrees in Hue.", "ended"),
    (("Play rock paper scissors with me.", "Ready! Say yours after three. One, two, three!"), "rock, paper or scissors from them", "Rock!", "I had scissors. You win!", "ended"),
    (("Remind me to call the bank.", "Yes. At what time?"), "the time of the reminder", "At three. How was your day, by the way?", "Three o'clock, it's set. My day was lovely, I saw a bird. How was yours?", "ended"),
    (ANIMAL, GUESS, "Wait, what time is it?", "Ten past four.", "same"),
    (ANIMAL, GUESS, "Hang on, somebody's at the door.", "Go, I'll wait.", "same"),
    (RIDDLE, "their answer to the riddle", "Hm, let me think. Don't tell me!", "I won't say a word.", "same"),
    (RIDDLE, "their answer to the riddle", "Can you say it again?", "What has hands and can't clap?", "same"),
    (QUIZ, "the capital of Peru", "Can you make the light a bit warmer first?", "There, warmer.", "same"),
    (TIMER, "how long the timer should be", "Hm, how long do eggs take?", "Seven minutes for soft ones, ten for hard ones.", "same"),
    (MAIL, "what the mail to Ana should say", "One second, I have to look something up.", "Take your time.", "same"),
    (MAIL, "what the mail to Ana should say", "Is she the one from Porto?", "Yes, Ana from Porto. You met her in May.", "same"),
    (FILM, "whether they want a funny or a quiet film", "What did we watch last time?", "The one about the lighthouse.", "same"),
    (STORY, "their next sentence of the story", "Ha, I need a moment for that.", "The boat can wait up there.", "same"),
    (("Give me a word and I'll find a rhyme.", "Here's one: moon."), "their rhyme for moon", "Did it rain today?", "A little, this morning.", "same"),
    (("Remind me to call the bank.", "Yes. At what time?"), "the time of the reminder", "Let me see when they open.", "Yes, have a look.", "same"),
    (ANIMAL, GUESS, "Does it have fur?", "Yes, it does!", "next question or guess, knows it has fur"),
    (ANIMAL, "their next guess at your animal, so far they know it has fur", "Is it a fox?", "No, but it lives in the forest too.", "next guess, not a fox, fur, lives in the forest"),
    (ANIMAL, "their next guess at your animal, so far they know it is small", "Is it a mouse?", "Yes! Now you think of one and I'll guess. Have you got one?", "that they have thought of an animal"),
    (RIDDLE, "their answer to the riddle", "A clock!", "Yes! Next one: What gets wetter the more it dries?", "answer to the second riddle"),
    (QUIZ, "the capital of Peru", "Lima.", "Right! And the capital of Norway?", "the capital of Norway"),
    (QUIZ, "the capital of Peru", "Santiago?", "No, that's Chile. One more try!", "another try at the capital of Peru"),
    (MAIL, "what the mail to Ana should say", "That we come on Friday.", "Good. At what time do you come?", "the time they come on Friday"),
    (FILM, "whether they want a funny or a quiet film", "Funny.", "I know two: the bear in London, or the two friends on a train. Which one?", "which of the two films"),
    (STORY, "their next sentence of the story", "It rolled down to the sea.", "But the sea was asleep. You!", "their next sentence, after the sea was asleep"),
    (("Book us a table for tonight.", "Yes! For how many of you?"), "how many people the table is for", "Four.", "Four. And at what time?", "the time of the table"),
    (RIDDLE, "their answer to the riddle", "Riddles are boring. Quiz me on animals.", "All right! Which animal sleeps standing up?", "answer to the quiz question"),
    (("Remind me to call the bank.", "Yes. At what time?"), "the time of the reminder", "In the afternoon.", "Any time in the afternoon? Say an hour, then I can set it.", "the hour in the afternoon"),
]
BANK = ("Remind me to call the bank.", "Yes. At what time?")
NAMES = ("Help me name my boat.", "Oh, yes! Should it be something brave or something soft?")
WORDS = ("Teach me some Spanish words.", "Gladly! What do you think 'gato' means?")
NUMBER = ("I'm thinking of a number, no, you think of one. One to a hundred.", "Got it. What's your guess?")
FRESH = [
    (RIDDLE, "their answer to the riddle", "Is it a glove?", "Close with the hands, but no. A glove has no numbers on it. Try again!", "another try at the riddle, not a glove, it has numbers"),
    (RIDDLE, "their answer to the riddle", "A clock, easy.", "Too easy for you! What has a neck but no head?", "answer to the new riddle"),
    (WORDS, "what they think 'gato' means", "A cat?", "Yes! And 'perro'?", "what 'perro' means"),
    (WORDS, "what they think 'gato' means", "A cake?", "Ha, no, that's French in your ear. It has whiskers. What is it?", "another try at 'gato', it has whiskers"),
    (NUMBER, "their first guess at your number", "Fifty.", "Higher!", "next guess, higher than fifty"),
    (NUMBER, "their next guess at your number, so far they know it is higher than fifty", "Seventy-five.", "Lower!", "next guess, between fifty and seventy-five"),
    (MAIL, "what the mail to Ana should say", "That the keys are with the neighbour.", "Got it. Which neighbour, so she finds them?", "which neighbour"),
    (NAMES, "whether the name should be brave or soft", "Something soft.", "Then Feather, or Little Cloud. Which one is it?", "which of the two names"),
    (("Order the usual pizza, please.", "Sure. The big one or the small one?"), "which size of pizza they want", "The big one.", "Big it is. To your home or to the office?", "where to bring it"),
    (BANK, "the time of the reminder", "Tomorrow.", "Tomorrow, good. At what hour?", "the hour tomorrow"),
    (("Can you find my friend's birthday?", "I can look. Which friend?"), "which friend they mean", "Minh.", "I know two of them. Minh from work, or Minh your cousin?", "which Minh"),
    (STORY, "their next sentence of the story", "I don't like stories after all. Ask me a riddle.", "As you wish! What goes up and never comes down?", "answer to the riddle"),
    (WORDS, "what they think 'gato' means", "How do you spell it?", "G, a, t, o.", "same"),
    (NUMBER, "their first guess at your number", "Is it warm in here or is it me?", "It's twenty-seven degrees, so it isn't you.", "same"),
    (NAMES, "whether the name should be brave or soft", "Hold on, the kettle.", "I'll be here.", "same"),
    (("Order the usual pizza, please.", "Sure. The big one or the small one?"), "which size of pizza they want", "How much is the big one?", "Eleven euros, and the small one is eight.", "same"),
    (RIDDLE, "their answer to the riddle", "Give me a hint.", "It hangs on many walls.", "same"),
    (("Can you find my friend's birthday?", "I can look. Which friend?"), "which friend they mean", "Oh, what was the name again...", "No hurry.", "same"),
    (WORDS, "what they think 'gato' means", "A cat, and now I need to work.", "A cat it is! Work well.", "ended"),
    (NUMBER, "their next guess at your number, so far they know it is higher than fifty", "Sixty-three!", "Sixty-three! That's it, in three goes!", "ended"),
    (NAMES, "whether the name should be brave or soft", "You know what, my daughter will choose.", "She'll find the best one.", "ended"),
    (("Order the usual pizza, please.", "Sure. The big one or the small one?"), "which size of pizza they want", "The small one.", "It's ordered, half an hour. Are you hungry already?", "ended"),
    (("Can you find my friend's birthday?", "I can look. Which friend?"), "which friend they mean", "Lena.", "Lena's is on the ninth of May.", "ended"),
    (NUMBER, "their first guess at your number", "Just tell me.", "It was sixty-three. Nobody ever guesses it.", "ended"),
]
assert len(CASES) == 40 and len(FRESH) == 24
assert [sum(c[4] == k for c in FRESH) for k in ("ended", "same")] == [6, 6]
used = {"calls": 0, "in": 0, "out": 0, "late": 0, "s": 0.0}
row, kept = 0, []


class Late(Exception):
    pass


def ask(system, told, most):
    """What the model writes, on one line. As `Ask::line`: a system message and one of the user."""
    global row
    body = {"model": os.environ["MODEL"], "messages": [{"role": "system", "content": system}, {"role": "user", "content": told}],
            "reasoning_effort": "none", "temperature": 0.3, "max_tokens": most, "stream": False}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {"Content-Type": "application/json",
                                     "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["KEY"]})
    used["calls"] += 1
    began = time.time()
    try:
        with urllib.request.urlopen(request, timeout=60 if used["calls"] == 1 else 20) as answer:
            got = json.load(answer)
    except urllib.error.HTTPError as why:
        end(f"refused: {why.code}")
    except Exception as why:
        used["late"] += 1
        row += 1
        print("  left out:", type(why).__name__)
        if row == 2:
            end("two in a row")
        time.sleep(float(os.environ.get("REST", "60")))
        raise Late from why
    row = 0
    usage = got.get("usage") or {}
    used["in"] += usage.get("prompt_tokens", 0)
    used["out"] += usage.get("completion_tokens", 0)
    used["s"] += time.time() - began
    return " ".join((got["choices"][0]["message"]["content"] or "").split())


def plain(what):
    return re.sub(r"^You are waiting for", "", what).strip().strip('".').strip()


def today(case):
    """As `waits_after` asks and reads them. The wait it leaves, None for none, and the two answers as they came."""
    (they0, lamp0), what, they, lamp, _ = case
    began = f'It began so:\nThey said: "{they0}"\n'
    first = ask(OVER, f'{began}Lamp said: "{lamp0}"\n\nNow:\nSo it was waiting for {what}.\nThey said: "{they}"\nLamp said: "{lamp}"', 400)
    word = re.match(r"\W*(\w*)", first)[1].lower()
    said = f'They said: "{they}"\nYou said: "{lamp}"'
    if word == "over":
        second = ask(NEW, f"You were waiting for {what}, and that is over now.\n{said}", 500)
    elif word:
        second = ask(STILL, f'{began}You said: "{lamp0}"\n\nYou are waiting for {what}.\n{said}', 500)
    else:
        return what, [first]
    now = plain(second)
    return (None if not now or now.lower().startswith("nothing") else now), [first, second]


def written(case):
    (they0, lamp0), what, they, lamp, _ = case
    got = ask(WRITTEN, f'It began so:\nThey said: "{they0}"\nYou said: "{lamp0}"\n\nYou were waiting for {what}.\n\nNow:\nThey said: "{they}"\nYou said: "{lamp}"', 500)
    now = plain(got)
    return (what if not now else None if now.lower().startswith("nothing") else now), [got]


def end(why=None):
    json.dump(kept, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=0)
    for part, arm in (("A", "written"), ("B", "today"), ("B", "written")):
        mine = [k for k in kept if (k["part"], k["arm"]) == (part, arm)]
        right = [k for k in mine if (k["now"] is None) == (k["right"] == "ended")]
        lost = sum(k["now"] is None and k["right"] != "ended" for k in mine)
        stuck = sum(k["now"] is not None and k["right"] == "ended" for k in mine)
        print(f"{part} {arm:7} right state {len(right)} of {len(mine)}; ended what is still open: {lost}; still waits for what has ended: {stuck}")
    print(used)
    sys.exit(why)


if "--check" in sys.argv:
    sys.exit(print(len(CASES), "and", len(FRESH), "exchanges, at most", len(CASES) + 3 * len(FRESH), "calls; texts", [len(t) for t in (OVER, STILL, NEW, WRITTEN)]))
for part, cases, arms in (("B", FRESH, (("today", today), ("written", written))), ("A", CASES, (("written", written),))):
    for n, case in enumerate(cases, 1):
        for arm, how in arms:
            try:
                now, wrote = how(case)
            except Late:
                continue
            kept.append({"part": part, "n": n, "arm": arm, "they": case[2], "right": case[4], "now": now, "wrote": wrote})
            print(json.dumps(kept[-1], ensure_ascii=False), flush=True)
end()
