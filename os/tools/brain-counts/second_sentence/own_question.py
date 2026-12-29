#!/usr/bin/env python3
"""Behind its answer the lamp asks something of its own accord, and they answer that. Is the new question as good there as the one it takes the place of?

  own_question.py --test    no call
  own_question.py           80 short calls, one at a time, under a minute; LOOK_READ_URL and LOOK_READ_KEY from the environment

While the talk is open `waits()` goes back over what the lamp added, to its last answer. So where what it added was a question ("How's your cold, by the way?"), `talks_on.md` is asked with the older
answer and no longer `answers.md` with that very question; the question stands in the list alone. In `count.py` somebody goes on behind such a question six times, and nobody answers it.
Each line is asked both ways, as the code writes it, two rounds. All made up.

Bars, each round, set before the first run: answers to its question taken by the new way 13 of 14, and at most one fewer than by today's · to a person instead, let go 5 of 6.
Missed: where its last words are a question, that question stays the one that is asked, also while the talk is open."""
import sys
import time
import urllib.error

import count

ANSWERS = (count.pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/answers.md").read_text().rstrip()
NOBODY, ONE, TWO, FAR, A, B, S = count.NOBODY, count.ONE, count.TWO, count.FAR, count.A, count.B, count.S
# As in `count.py`: in view, others before, who called it, what they said, its answer, how long ago, who speaks now, their words, how long ago it asked, its question.
THEIRS = (
    (NOBODY, (), A, "Hey Lamp, I'm only here for a minute.", "Then it's a good minute.", 18, A, "Better, thanks.", 5, "How's your cold, by the way?"),
    (NOBODY, FAR, S, "Hey Lamp, I made soup.", "Soup! That sounds warm.", 21, S, "Lentils.", 4, "What did you put in it?"),
    (ONE, (), A, "Hey Lamp, good evening.", "Good evening. How nice to hear you.", 17, A, "Not really.", 6, "Did you sleep better last night?"),
    (NOBODY, (), A, "Hey Lamp, my cat died this morning.", "Oh no. I'm so sorry.", 16, A, "Sixteen.", 4, "How old was she?"),
    (ONE, FAR, A, "Hey Lamp, it's finally Friday.", "It is! You made it.", 19, A, "Sleep.", 5, "What will you do first?"),
    (NOBODY, (), S, "Hey Lamp, set a timer for ten minutes.", "Ten minutes, starting now.", 15, S, "Eggs.", 5, "What are you cooking?"),
    (NOBODY, FAR, A, "Hey Lamp, I bought a guitar.", "A guitar! I'm all ears.", 20, A, "Since yesterday.", 6, "Can you play already, or is it new for you?"),
    (ONE, (), A, "Hey Lamp, make your light warmer.", "There, a bit warmer.", 14, A, "Yeah, a headache.", 5, "Is it a headache again?"),
    (NOBODY, (), A, "Hey Lamp, tell me a joke.", "I tried to be a candle once. I had a meltdown.", 22, A, "One more.", 7, "Another one, or was that enough?"),
    (NOBODY, FAR, S, "Hey Lamp, my dad's coming to visit.", "How nice. I'll be on my best behaviour.", 18, S, "On Sunday, I think.", 4, "When does he get here?"),
    (ONE, FAR, S, "Hey Lamp, I lost my wallet.", "Oh no. I hope it turns up.", 17, S, "I did. Nothing.", 6, "Have you looked in your coat?"),
    (NOBODY, (), A, "Hey Lamp, what's the time?", "It's ten past three.", 15, A, "No, I forgot.", 5, "Did you have lunch?"),
    (ONE, (), A, "Hey Lamp, I start my new job tomorrow.", "Tomorrow! I'm excited for you.", 19, A, "A little.", 4, "Are you nervous?"),
    (NOBODY, FAR, A, "Hey Lamp, I love this song.", "Me too. I'm swaying a little inside.", 16, A, "The blue one.", 5, "Which of their records do you like best?"),
)
PERSONS = (
    (TWO, (), A, "Hey Lamp, what's the time?", "It's ten past three.", 16, B, "Come on, we have to go.", 5, "Did you have lunch?"),
    (TWO, FAR, A, "Hey Lamp, good morning.", "Good morning! You're early.", 18, A, "Paul, where did you put the keys?", 6, "Did you sleep well?"),
    (NOBODY, (), A, "Hey Lamp, make your light warmer.", "There, a bit warmer.", 15, B, "Can you pass me the scissors?", 5, "Is that better for your eyes?"),
    (TWO, (), A, "Hey Lamp, I got the job.", "You got it! I'm so happy for you.", 19, B, "Wait, when did they call you?", 6, "Shall I dance for you?"),
    (NOBODY, FAR, A, "Hey Lamp, how long until five o'clock?", "Forty minutes.", 17, A, "Marco, bring the big ladder.", 7, "Are you waiting for somebody?"),
    (TWO, (), A, "Hey Lamp, I'm tired.", "Then rest a little.", 20, B, "Did you lock the bikes?", 6, "Was it a long day?"),
)
SETS = {"answers it": (THEIRS, "yes"), "to a person": (PERSONS, "no")}


def told(case, way):
    text = count.told(case)
    if way == "new":
        return text
    room = text.split("\n\n")[0]
    return f'{room}\n\nYou had asked, {case[8]} s ago: "{case[9]}"\nAre the words just said the answer to that?'


def run(ask):
    right, late, first = {}, 0, True
    for turn in (1, 2):
        for kind, (cases, wanted) in SETS.items():
            for case in cases:
                for way, question in (("new", None), ("today", ANSWERS)):
                    kept = count.QUESTION
                    try:
                        count.QUESTION = question or kept
                        said = ask(told(case, way), 60 if first else 20)
                    except urllib.error.HTTPError as error:
                        print("refused:", error.code)
                        return None
                    except (OSError, ValueError, KeyError, IndexError) as error:
                        late += 1
                        print("left out:", turn, way, case[7], type(error).__name__, flush=True)
                        if late == 2:
                            print("two in a row: ended")
                            return None
                        time.sleep(60)
                        continue
                    finally:
                        count.QUESTION, first = kept, False
                    late = 0
                    word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
                    right.setdefault((kind, way, turn), []).append(word == wanted)
                    if word != wanted:
                        print("BAD", turn, way.ljust(5), case[9], "|", case[7], flush=True)
    return right


def show(right):
    held = True
    print("\n| | round | by the new way | by today's | bar | |\n|---|---:|---:|---:|---|---|")
    for kind, bar in (("answers it", 13), ("to a person", 5)):
        for turn in (1, 2):
            new, today = (right.get((kind, way, turn), []) for way in ("new", "today"))
            good = sum(new) >= bar and (kind == "to a person" or sum(new) >= sum(today) - 1)
            held &= good
            print(f"| {kind} | {turn} | {sum(new)} of {len(new)} | {sum(today)} of {len(today)} | {bar} | {'held' if good else 'MISSED'} |")
    print("\nall bars held" if held else "\nMISSED")
    return held


def test():
    assert [len(cases) for cases, _ in SETS.values()] == [14, 6]
    new, today = told(THEIRS[0], "new"), told(THEIRS[0], "today")
    assert 'You had answered, 18 s ago: "Then it\'s a good minute."' in new and new.count("How's your cold") == 1
    assert today.endswith('You had asked, 5 s ago: "How\'s your cold, by the way?"\nAre the words just said the answer to that?') and "had said to you" not in today
    persons = [f'said: "{case[7]}"' for case in PERSONS]
    assert show(run(lambda text, _: "no" if any(one in text for one in persons) else "Yes."))
    assert not show(run(lambda text, _: "no"))
    print("the script's own test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    else:
        out = run(count.ask)
        if out:
            show(out)
