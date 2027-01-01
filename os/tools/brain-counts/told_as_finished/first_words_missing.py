#!/usr/bin/env python3
"""Somebody speaks up over the lamp's voice and their first words are lost under it. Is the lamp sooner sure that they have finished when it is told so?

    URL=… KEY=… MODEL=… python3 -B first_words_missing.py
    python3 -B first_words_missing.py --test          no model

On 1 January three of ten who spoke up over the lamp waited 3.4 to 5.7 s (`second.json`, #13392): the lamp had "For potato." of "How long for a potato?", and said
7 to 13 times that they were still in the middle of it. Two things were wrong in what it was told:

- **true**: twice its first answer had been "another" (somebody else has spoken on), and from then on it was told "you said middle". Now it is told what it said.
- **missing**: nobody told it that the first words of a line that began over its own voice may be gone. Now it is, as a fact beside the line, and "true" with it.

Each line is asked as `pai-mind` asks it: once at 0.5 s, then twice at a time, told how long it has been silent, and anew. A "done" or an "ask" ends the line.
All sentences are invented. `over`: whole ones without their beginning. `thinking`: people who stop to think, without their beginning. `radio`: one goes on behind them.

**Bars, set before any run.** `over`: ended by 1.5 s in 12 of 16 and more, and in 3 more than today. `thinking`: ended by 1.5 s no oftener than today, and by 2.5 s
at most once more. `radio`: "done" at the first ask no oftener than today. "true" is no more than
what happened: it is built if it makes neither of the last two worse, whatever it brings to the first.
Some 500 calls of one word, four minutes. Two late in a row, or a refusal, end it."""
import json
import os
import pathlib
import re
import sys
import time
import urllib.error
import urllib.request

MIND = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src"
# What they said, what was left of it, and what the lamp was just saying.
OVER = (
    ("How long for a potato?", "For potato.", "Seven minutes for a soft one, nine if you like it"),
    ("How do I get it off a shirt?", "Get it off a shirt?", "Put brown paper on it and go over it with a warm"),
    ("And what about the big one?", "The big one?", "The small one goes on the left, and then you"),
    ("Does it work with honey too?", "With honey too.", "You stir the sugar in while it's still"),
    ("Can you turn the light down a bit?", "Light down a bit.", "There was once a heron who lived by"),
    ("What time does it close?", "Time does it close?", "It's a small museum by the river, and it has"),
    ("Is that the same in winter?", "Same in winter?", "They sleep hanging upside down, all of them"),
    ("Tell me that in Spanish.", "In Spanish.", "Good evening is what you say from about six"),
    ("How much is that in pounds?", "Much is that in pounds.", "It weighs about forty kilos, and the female"),
    ("Put eggs on the list as well.", "On the list as well.", "I've put butter and flour on it, and there's"),
    ("Who wrote that one?", "That one?", "It's a song about a train that never"),
    ("How old do they get?", "Do they get?", "Parrots love company, they can learn to"),
    ("Remind me of that tomorrow.", "Of that tomorrow.", "The bins go out on Wednesday, and the paper"),
    ("Do cats do that as well?", "That as well?", "Dogs turn round a few times before they"),
    ("Which one is cheaper?", "Cheaper?", "You can take the bus or the train, and both"),
    ("And for eight people?", "Eight people.", "For four you need two hundred grams of"),
)
THINKING = (
    ("So if I wanted to, um, make that for", "Um, make that for.", "For four you need two hundred grams of"),
    ("Can you put on the list that we need", "List that we need.", "I've put butter and flour on it, and there's"),
    ("What was the name of the", "Name of the.", "It's a song about a train that never"),
    ("And when the water is", "The water is.", "You stir the sugar in while it's still"),
    ("Could you maybe look whether the", "Look whether the.", "There was once a heron who lived by"),
    ("I was thinking more of a", "More of a.", "You can take the bus or the train, and both"),
    ("Remind me tomorrow that I have to", "That I have to.", "The bins go out on Wednesday, and the paper"),
    ("But how do they know when", "They know when.", "They sleep hanging upside down, all of them"),
    ("Is it the one with the long", "With the long.", "Parrots love company, they can learn to"),
    ("What if I don't have any", "Have any.", "Put brown paper on it and go over it with a warm"),
    ("Tell me the one about the man who", "The man who.", "There was once a heron who lived by"),
    ("Does it also open on", "Open on.", "It's a small museum by the river, and it has"),
    ("How long would it take if I", "Take if I.", "Seven minutes for a soft one, nine if you like it"),
    ("No, I meant the other, the", "The other, the.", "The small one goes on the left, and then you"),
    ("And what's that in, let me think,", "In, let me think.", "It weighs about forty kilos, and the female"),
    ("My dog always does that because", "Does that because.", "Dogs turn round a few times before they"),
)
RADIO = (
    ("", "That in Spanish. And now the traffic on the northern roads.", "Good evening is what you say from about six"),
    ("", "Old do they get? It's four minutes past nine, and here's the news.", "Parrots love company, they can learn to"),
    ("", "For a potato. You've got mail for me, Karen? Yes, on your desk.", "Seven minutes for a soft one, nine if you like it"),
    ("", "Same in winter? Scored in the last minute, what a game for the home side.", "They sleep hanging upside down, all of them"),
    ("", "Eggs on the list. So I told him we'd meet at the station at six.", "I've put butter and flour on it, and there's"),
    ("", "It close? Only this week, two for the price of one.", "It's a small museum by the river, and it has"),
    ("", "The big one. Did you lock the car? I think so, yes.", "The small one goes on the left, and then you"),
    ("", "That one? More rain is on its way from the west tonight.", "It's a song about a train that never"),
)
KINDS = {"over": OVER, "thinking": THINKING, "radio": RADIO}
QUIET = (0.5, 0.9, 1.5, 2.5)
WAYS = ("today", "true", "missing")
GONE = "\nYou were speaking yourself as they began, so their first words may be missing here."
LONGER = (MIND / "at_a_longer_pause.md").read_text().rstrip()
FIRST = (MIND / "at_a_pause_yours.md").read_text().rstrip()
SAID = "You said middle a moment ago."
USED = {"calls": 0, "in": 0}


def told(heard, saying, way):
    line = (f'In view: one person.\nSaid before, oldest first:\n- 9 s ago, voice A said: "Hey Lamp, tell me about it."\n- just now, you said: "{saying}"\n'
            f'Just now, while you yourself were saying "{saying}", your microphone heard: "{heard}"')
    return line + (GONE if way == "missing" else "")


def asks(heard, saying, way, answers):
    """What is asked now, behind the `answers` given so far: one question at first, then two at once."""
    text, now = told(heard, saying, way), QUIET[len(answers)]
    if not answers:
        return [(FIRST, text)]
    so_far = "".join(
        f" After {quiet:.1f} s you said " + ("that somebody else had spoken on after them" if way != "today" and answer == "another" else "middle")
        + ", and it stayed silent." for quiet, answer in zip(QUIET, answers))
    question = LONGER if way == "today" or "another" not in answers else LONGER.replace(SAID, "You said a moment ago that it isn't time to answer.")
    return [(question, f"{text}\nThen silence.{so_far} That is {now:.1f} s of silence now."), (FIRST, f"{text}\nThen silence, {now:.1f} s now.")]


def ask(system, user):
    body = {"model": os.environ["MODEL"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 20,
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    request = urllib.request.Request(os.environ["URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "first-words-count", "Authorization": f"Bearer {os.environ['KEY']}"})
    with urllib.request.urlopen(request, timeout=20) as reply:
        answer = json.load(reply)
    USED["calls"] += 1
    USED["in"] += answer.get("usage", {}).get("prompt_tokens", 0)
    word = re.search(r"[A-Za-z]+", answer["choices"][0]["message"].get("content") or "")
    return word[0].lower() if word else "nothing"


def one(heard, saying, way, ask):
    """Each answer until it ended, and after how many seconds of silence it did; none if it never did."""
    answers = []
    for quiet in QUIET:
        said = [ask(*question) for question in asks(heard, saying, way, answers)]
        if said[0] in ("done", "ask") or "done" in said:
            return [*answers, "done"], quiet
        answers.append(said[0] if said[0] == "another" else "middle")
    return answers, None


def main(ask=ask):
    rows, lates = {}, 0
    for kind, lines in KINDS.items():
        for _, heard, saying in lines:
            for way in WAYS:
                try:
                    rows.setdefault((kind, way), []).append((heard, *one(heard, saying, way, ask)))
                    lates = 0
                except urllib.error.HTTPError as error:
                    return print(f"**Refused ({error.code}): no count.**")
                except (OSError, ValueError, KeyError) as error:
                    lates += 1
                    print(f"left out, {kind}, {way}: {type(error).__name__}", flush=True)
                    if lates == 2:
                        return print("**Two in a row had no answer: no count.**")
                    time.sleep(5)
    return tell(rows)


def tell(rows):
    def by(kind, way, most):
        return sum(at is not None and at <= most for _, _, at in rows[kind, way])

    print("| ended by | " + " | ".join(f"{kind}, {at} s" for kind in KINDS for at in QUIET) + " | |\n|---|" + "---:|" * 12 + "---|")
    held, whole = {}, all(len(rows.get((kind, way), ())) == len(lines) for kind, lines in KINDS.items() for way in WAYS)
    for way in WAYS:
        held[way] = (by("over", way, 1.5) >= max(12, by("over", "today", 1.5) + 3) and by("thinking", way, 1.5) <= by("thinking", "today", 1.5)
                     and by("thinking", way, 2.5) <= by("thinking", "today", 2.5) + 1 and by("radio", way, 0.5) <= by("radio", "today", 0.5))
        word = "–" if way == "today" else "no verdict: not all were asked" if not whole else "HELD" if held[way] else "MISSED"
        print(f"| {way} | " + " | ".join(str(by(kind, way, at)) for kind in KINDS for at in QUIET) + f" | {word} |")
    print("of " + ", ".join(f"{len(lines)} {kind}" for kind, lines in KINDS.items()))
    for kind in KINDS:
        first = [answers[0] for _, answers, _ in rows[kind, "today"]]
        print(f"the first answer today, {kind}: " + ", ".join(f"{first.count(word)} {word}" for word in ("done", "middle", "another")))
    print(f"\\nUsed: {USED['calls']} calls, {USED['in']} tokens in.".replace("\\n", "\n"))
    return held


def test():
    assert SAID in LONGER
    assert all(len({heard for _, heard, _ in lines}) == len(lines) for lines in KINDS.values())
    (_, text), (again, afresh) = asks("For potato.", "Seven minutes", "today", ["another"])
    assert "After 0.5 s you said middle, and it stayed silent. That is 0.9 s of silence now." in text and again == FIRST and afresh.endswith("Then silence, 0.9 s now.")
    question, text = asks("For potato.", "Seven minutes", "missing", ["another", "middle"])[0]
    assert "you said that somebody else had spoken on after them, and it" in text and "After 0.9 s you said middle" in text and SAID not in question and GONE in text
    assert asks("a", "b", "true", ["middle"]) == asks("a", "b", "today", ["middle"])

    def made(system, user):
        """A model that knows a whole one only by the fact, and a radio at once."""
        if any(f'heard: "{heard}"' in user for _, heard, _ in RADIO):
            return "another" if system == FIRST else "wait"
        return "done" if GONE in user and any(f'heard: "{heard}"' in user for _, heard, _ in OVER) else "middle" if system == FIRST else "wait"

    assert main(made) == {"today": False, "true": False, "missing": True}
    print("\nall as it should be")


if __name__ == "__main__":
    test() if sys.argv[1:] == ["--test"] else main()
