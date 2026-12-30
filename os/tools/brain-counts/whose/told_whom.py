#!/usr/bin/env python3
"""Two people talk beside the lamp, and one more line comes. Does the judge know better whom it was for, once it's told what the lamp knows of the lines before?

  told_whom.py dry      sends nothing: one ask of each way
  told_whom.py --test   the script by itself: that each end can come
  told_whom.py [OUT]    at most 480 short calls, one at a time. LOOK_READ_URL and LOOK_READ_KEY from the environment.

Test lamp, 30 Dec (#13196): of 45 lines wrongly taken by their words alone, 17 were a murmur among people with no talk open, and none of 41 right ones was.
The judge is told of each line before only that "somebody said" it, though the lamp had decided whom it was for. Four ways, over the same lines:

  0  as today                                  a  whom each line before was for: "somebody said, to another person: …"
  b  how many sentences of others there were since the lamp's last word         c  both

Six kinds, ten each: `murmur` and `dictated` (somebody dictates to a device that says nothing) are for others; `first`, `answer`, `again` and `behind`
(somebody who has just dictated turns to the lamp without its name) are the lamp's. Every line before stands as the lamp had decided rightly; what
a wrong verdict drags after it, this doesn't show, but for `again`, where the first asking stands as "to another person".
All lines are made up. On the lamp the talk's model is asked this; here our Qwen is, in the same words, as that one is closed for counts. **So nothing goes in by
this. It can only throw a way out:** one that has fewer of the lamp's own lines right than today, in either round of any of the four kinds by two or more, or in all
four together by three or more. If two are left, the one told in fewer words goes to the lamp first. More than one answer missing in a kind: no verdict."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[4]
QUESTION = ROOT / "os/crates/mind/src/for_me_yours.md"
ROUNDS, WAYS = 2, ("0", "a", "b", "c")
WORDS = ("lamp", "person", "phone", "self", "pet", "radio")
KINDS = {"murmur": False, "dictated": False, "first": True, "answer": True, "again": True, "behind": True}
TALKS = (
    ("The lift is stuck again.", "Since when?", "Since this morning, I think.", "Then I'll take the stairs."), ("They changed the menu downstairs.", "Is it any good?", "The soup was cold.", "I'll bring my own tomorrow."),
    ("Her talk was very short.", "Did people like it?", "Everybody was hungry anyway.", "She should do it again."), ("I finally fixed that bike.", "The blue one?", "No, the old one.", "He'll be happy."),
    ("My coat is still wet.", "Hang it by the window.", "There is no room there.", "Then take the chair."), ("We painted the kitchen.", "Which colour?", "A sort of yellow.", "That must look warm."),
    ("The bus was late again.", "Mine as well.", "I waited twenty minutes.", "You should cycle."), ("Our neighbour has a new puppy.", "How old is it?", "Nine weeks.", "It must be so small."),
    ("I can't find my umbrella.", "Look behind the door.", "I did that already.", "Take mine then."), ("They moved the meeting to Friday.", "In the morning?", "After lunch, she said.", "That suits me better."))
DICTATED = (
    ("New paragraph. The second part is about the garden.", "It should not be longer than one page.", "Put the picture behind the title."), ("Write to Anna that the boxes are here.", "Say that there are four of them.", "And ask her when she can come."),
    ("Rename the first folder to March.", "Move the three old files into it.", "Leave the last one where it is."), ("The meeting begins at nine.", "Everybody brings their own numbers.", "Send it to the whole group."),
    ("First point, the door still sticks.", "Second point, the paint is not dry.", "Third point, we need more screws."), ("Open the letter from yesterday.", "Change the date to the fourth.", "Take out the last sentence."),
    ("Make a list of all the chairs.", "Put the broken ones at the end.", "Add a column for the colour."), ("The answer to Paul is no.", "Thank him for the offer.", "Tell him that we try again in spring."),
    ("Start the test once more.", "Stop it if the first one fails.", "Write the result under the old one."), ("Draw a line under the table.", "Make the first row a bit wider.", "Use the same blue as before."))
CALLED = (("How many legs does a spider have?", "Eight."), ("What is the capital of Norway?", "Oslo."), ("How many minutes are in two hours?", "A hundred and twenty."), ("What colour is a banana?", "Yellow."), ("What is seven times eight?", "Fifty-six."))
MURMURS = ("Yeah.", "Okay.", "Mm-hmm.", "Right.", "Yeah, okay.", "Oh.", "Good.", "Okay, okay.", "Yeah, yeah.", "Alright then.")
QUESTIONS = ("What is one plus one?", "What time is it?", "How many days are in April?", "What is the largest ocean?", "How do you spell necessary?", "Who painted the Mona Lisa?", "What is the opposite of up?", "How far away is the moon?", "What day is it today?", "What is twelve times four?")
OTHER = ("How many wheels does a tricycle have?", "What is the capital of Spain?", "Can you make your light warmer?", "Which planet is the largest?", "Set a timer for five minutes.", "What is nine times six?", "What do bees make?", "Will it rain tonight?", "Turn your light off, please.", "Tell me something funny.")
ASKED = (("set a timer", "For how long?", "Ten minutes."), ("wake me up tomorrow", "At what time?", "At seven."), ("remind me of something", "Of what, and when?", "Of the washing, at six."), ("change your colour", "To which one?", "The red one."), ("I have a question", "Sure. What is it?", "How tall is a giraffe?"),
         ("cancel the alarm", "Which one, seven or eight?", "The first one."), ("tell me a story", "What about?", "About a boat."), ("I'm hungry", "What would you like?", "Something warm."), ("make it brighter", "Is this enough?", "Yes."), ("add something to the list", "What should I add?", "Milk."))


def cases():
    """Kind, the lines before as (seconds ago, "you", "somebody" or whom somebody said it to, words), oldest first, and the line itself."""
    for n in range(10):
        talk, more, dictated = TALKS[n], TALKS[(n + 5) % 10], DICTATED[n]
        to = "to another person"
        asked, answered = CALLED[n % 5]
        call = [(48 + n, "", "Hey Lamp, " + asked[0].lower() + asked[1:]), (45 + n, "you", answered)]
        yield "murmur", call + [(at, to, words) for at, words in zip((35, 31, 27, 22, 15, 10, 4), talk + more[:3])], MURMURS[n]
        spoken = [(at, "to themselves" if n % 2 else to, words) for at, words in zip((30, 22, 14), dictated)]
        yield "dictated", (call if n % 2 else []) + spoken, DICTATED[(n + 1) % 10][0]
        yield "first", [(at, to, words) for at, words in zip((21, 17, 12, 7), talk)], QUESTIONS[n]
        said, back, reply = ASKED[n]
        yield "answer", [(at, to, words) for at, words in zip((24, 20), talk)] + [(8, "", "Hey Lamp, " + said + "."), (5, "you", back)], reply
        yield "again", [(at, to, words) for at, words in zip((25, 21), more)] + [(8, to, OTHER[n])], OTHER[n]
        yield "behind", spoken, QUESTIONS[(n + 3) % 10]


def told(case, way):
    """As `told_with` in `for_me.rs` has it: nobody in view, no voice known."""
    _, before, words = case
    lines = []
    for at, whom, said in before:
        if whom == "you":
            lines.append(f'- {at} s ago, you said: "{said}"\n')
        else:
            to = f", {whom}" if whom and way in "ac" else ""
            lines.append(f'- {at} s ago, somebody said{to}: "{said}"\n')
    since = 0
    for _, whom, _ in before:
        since = 0 if whom in ("", "you") else since + 1
    count = f"Since you last said something, others have said {since} {'thing' if since == 1 else 'things'} that {'was' if since == 1 else 'were'} not for you.\n" if way in "bc" and since else ""
    return f'In view: nobody.\nSaid before, oldest first:\n{"".join(lines)}{count}Just now, somebody said: "{words}"'


def ask(text, within):
    body = {"model": "qwen/qwen4-35b-a3b", "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": QUESTION.read_text().rstrip()}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        said = json.load(answer)["choices"][0]["message"].get("content") or ""
    word = "".join(c for c in said.split()[0] if c.isalpha()).lower() if said.strip() else ""
    if word not in WORDS:
        raise ValueError("another word")
    return word


def right(rows):
    count = {}
    for row in rows:
        key = (row["way"], row["kind"], row["round"])
        good, all_of_them = count.get(key, (0, 0))
        count[key] = (good + ((row["word"] == "lamp") == KINDS[row["kind"]]), all_of_them + 1)
    return count


def verdict(rows):
    count = right(rows)
    if any(count.get((way, kind, turn), (0, 0))[1] < 9 for way in WAYS for kind in KINDS for turn in range(1, ROUNDS + 1)):
        return "NO VERDICT: too few answers in a kind"
    ends = []
    for way in WAYS[1:]:
        out = False
        for turn in range(1, ROUNDS + 1):
            lost = [count[("0", kind, turn)][0] - count[(way, kind, turn)][0] for kind, lamps in KINDS.items() if lamps]
            out |= max(lost) >= 2 or sum(lost) >= 3
        ends.append(f"{way}: {'OUT' if out else 'stays'}")
    return " · ".join(ends)


def table(rows):
    count = right(rows)
    print("\n| right, by round | " + " | ".join(WAYS) + " |\n|---|" + "---:|" * len(WAYS))
    for kind, lamps in KINDS.items():
        print(f"| {kind} ({'the lamp' if lamps else 'others'}) | " + " | ".join(" · ".join("{} of {}".format(*count.get((way, kind, turn), (0, 0))) for turn in range(1, ROUNDS + 1)) for way in WAYS) + " |")
    print("\n" + verdict(rows))


def test():
    lines = list(cases())
    assert [sum(case[0] == kind for case in lines) for kind in KINDS] == [10] * 6

    def played(fails):
        return [{"way": way, "kind": case[0], "round": turn, "word": "lamp" if KINDS[case[0]] != fails(way, case[0], turn, at // 6) else "person"}
                for turn in range(1, ROUNDS + 1) for at, case in enumerate(lines) for way in WAYS]
    for fails, end in ((lambda w, k, t, n: False, "a: stays · b: stays · c: stays"), (lambda w, k, t, n: w == "a" and k == "again" and t == 2 and n < 2, "a: OUT · b: stays · c: stays"),
                       (lambda w, k, t, n: w == "b" and KINDS[k] and k != "first" and n < 1, "a: stays · b: OUT · c: stays"), (lambda w, k, t, n: w == "c" and k == "murmur", "a: stays · b: stays · c: stays"),
                       (lambda w, k, t, n: k == "first" and n < 5, "a: stays · b: stays · c: stays")):
        assert verdict(played(fails)) == end, verdict(played(fails))
    assert verdict(played(lambda *a: False)[:-48]).startswith("NO VERDICT")
    for case in lines:
        ways = [told(case, way) for way in WAYS]
        assert (ways[0] == ways[1]) is not any(whom.startswith("to") for _, whom, _ in case[1]) and "not for you" not in ways[0] + ways[1], case
    assert told(lines[3], "b") == told(lines[3], "0"), "behind its own question nobody else has spoken"
    print("ok; calls", ROUNDS * len(lines) * len(WAYS))


def main(argv):
    if argv == ["--test"]:
        return test()
    if argv == ["dry"]:
        print(*(told(next(cases()), way) for way in WAYS), sep="\n\n")
        return None
    rows, late, first = [], 0, True
    for turn in range(1, ROUNDS + 1):
        for case in cases():
            for way in WAYS:
                try:
                    word, late = ask(told(case, way), 60 if first else 20), 0
                    rows.append({"round": turn, "kind": case[0], "way": way, "words": case[2], "word": word})
                except urllib.error.HTTPError as error:
                    print("refused:", error.code)
                    return table(rows)
                except (OSError, ValueError, KeyError, IndexError) as error:
                    late += 1
                    print("left out:", turn, case[0], way, type(error).__name__, flush=True)
                    if late == 2:
                        print("two in a row: ended")
                        return table(rows)
                first = False
            print(turn, case[0].ljust(8), case[2], [row["word"] for row in rows[-4:]], flush=True)
    table(rows)
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))
    return None


if __name__ == "__main__":
    main(sys.argv[1:])
