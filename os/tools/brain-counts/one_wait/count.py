#!/usr/bin/env python3
"""What does the talk wait for now? (Mirror PM, 27 Dec, written before any run; row 5 of the PM's table of small questions.)
While something is open between the lamp and somebody, `asked_first.rs` asks two questions after each answer: is it over
(waits_over.md), then what is still waited for (waits_still.md, or waits_new.md after "over"). The second can contradict the
first. Here forty invented exchanges are asked both ways:

today   the two, with the program's own texts and its own reading of the answers (`waits_after`)
one     one question (one.md): goes on, now: what, or ended. Any other word changes nothing: it waits as before

Bars, before any run: `one` has the right state (still waiting or not) in at least 38 of 40 and in no fewer than `today`; it ends
nothing that is still open more often than `today`; and of the twelve that go over to something else, what it waits for is
right by eye in at least 11. With `today` at 39 or 40 and no contradiction, the change is only worth its one call less.
120 calls, some 350 tokens each, one at a time; the first may take 60 s, later ones 20. A late one is left out with its exchange,
and a minute's wait follows; two in a row or a refusal end it. URL, KEY, MODEL, OUT. --check runs nothing."""
import json, os, re, sys, time, urllib.error, urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
MIND = HERE.parents[2] / "crates/mind/src"
OVER, STILL, NEW = ((MIND / f"waits_{name}.md").read_text() for name in ("over", "still", "new"))
ONE = (HERE / "one.md").read_text()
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
assert len(CASES) == 40 and [sum(c[4] == k for c in CASES) for k in ("ended", "same")] == [16, 12]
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


def one(case):
    (they0, lamp0), what, they, lamp, _ = case
    got = ask(ONE, f'It began so:\nThey said: "{they0}"\nYou said: "{lamp0}"\n\nYou were waiting for {what}.\n\nNow:\nThey said: "{they}"\nYou said: "{lamp}"', 500)
    low = got.lower().lstrip('"* ')
    if low.startswith("ended"):
        return None, [got]
    if low.startswith("now") and plain(got.split(":", 1)[-1]):
        return plain(got.split(":", 1)[-1]), [got]
    return what, [got]


def end(why=None):
    json.dump(kept, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=0)
    both = {k["n"] for k in kept if k["arm"] == "today"} & {k["n"] for k in kept if k["arm"] == "one"}
    for arm in ("today", "one"):
        mine = [k for k in kept if k["arm"] == arm and k["n"] in both]
        right = [k for k in mine if (k["now"] is None) == (k["right"] == "ended")]
        lost = sum(k["now"] is None and k["right"] != "ended" for k in mine)
        stuck = sum(k["now"] is not None and k["right"] == "ended" for k in mine)
        print(f"{arm:6} right state {len(right)} of {len(mine)}; ended what is still open: {lost}; still waits for what has ended: {stuck}")
    two = [k["wrote"] for k in kept if k["arm"] == "today" and len(k["wrote"]) == 2]
    on = sum(not a.lower().startswith("over") and plain(b).lower().startswith("nothing") for a, b in two)
    print(f"today's second contradicts its first ('on', then 'nothing'): {on} of {len(two)}")
    known = ("goes on", "now", "ended")
    print("one: another word:", sum(not k["wrote"][0].lower().lstrip('"* ').startswith(known) for k in kept if k["arm"] == "one"))
    print(used)
    sys.exit(why)


if "--check" in sys.argv:
    sys.exit(print(len(CASES), "exchanges, at most", 3 * len(CASES), "calls; texts", [len(t) for t in (OVER, STILL, NEW, ONE)]))
for n, case in enumerate(CASES, 1):
    for arm, how in (("today", today), ("one", one)):
        try:
            now, wrote = how(case)
        except Late:
            continue
        kept.append({"n": n, "arm": arm, "they": case[2], "right": case[4], "now": now, "wrote": wrote})
        print(json.dumps(kept[-1], ensure_ascii=False), flush=True)
end()
