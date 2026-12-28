#!/usr/bin/env python3
"""Somebody tells the lamp about themselves, right after it asked or said something kind. "Was it smoky in here, or was that just me?" "It was a long
day." On 28 Dec at 20:52 that was said to nobody but the lamp, and judged as said to a person (#13038). `answers.md` asks only whether a line is
the answer to its question, and that one isn't. `goes_on.md`, in its place, asks whether they say it to the lamp, and also where its last words were no question.

  goes_on.py dry      sends nothing: prints two asks
  goes_on.py [OUT]    346 short calls, one at a time, 183 with ROUNDS=1. LOOK_READ_URL, LOOK_READ_KEY and TALK as for `count.py`.

Every line is made up; the two of `HERS` are after the PM's evening, with ten pauses each. `told` are twenty talks, each 3 s and 15 s after the lamp's words; `elsewhere`
the same twenty sentences, said to somebody else in the room or into a phone. `answers`, `others` are the lines of `answers.py` where nobody has
spoken since the lamp did: where somebody has, the question isn't asked at all (`for_me::waits`). `after`: to somebody else, behind words of the lamp's that ask nothing.

Bars, before any call. Each round: told 18 of 20 after 3 s and 18 of 20 after 15 s, elsewhere 19 of 20. Once: hers 19 of 20. Over both rounds: answers 79 of
88 (`answers.md` had 83 of 90), others 52 of 58, after 18 of 20. If one falls, this text falls.

Counted on 28 Dec at 21:18 (`2323-builder-4-goes-on.txt`): told 40 and 39 of 40, hers 20 of 20, answers 87 of 88, others 56 of 58, after 20 of 20, and
elsewhere 34 of 40, bar 38. In all six that were taken wrongly the lamp had spoken into somebody else's talk. That stood in the list, and nothing behind the words said so.
So now the ask ends with what the lamp knows of it: whose words came before its own and whether they were for it (the judge had said so of that very line),
and how the speaker stands. Twenty more talks were written before the second count, `fresh`. The same bars, and fresh: told 18 of 20, elsewhere 19 of 20."""
import json
import os
import pathlib
import sys
import time
import urllib.error

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import answers  # noqa: E402
import count  # noqa: E402
from count import AWAY, ONE, TABLE, TWO  # noqa: E402

NEW, OLD = ((HERE / name).read_text().rstrip() for name in ("goes_on.md", "answers.md"))
NOBODY = "In view: nobody.\n"
# Others far off, before the lamp spoke; and what the person had said to it.
FAR = ((71, "somebody", "The second one from the left."), (58, "somebody", "Is it in there?"), (44, "somebody", "Try the other cable."))
HALL = ((66, "somebody", "See you on Monday then."), (39, "somebody", "Not that door."))
# In view, what was said before, the lamp's words, theirs.
TALKS = (
    (NOBODY, FAR, "Hi, you're back! Is it still raining?", "It was a long day."),
    (NOBODY, HALL, "Oh no. What happened?", "I forgot an important meeting."),
    (ONE + AWAY, FAR, "You look a bit pale. Did you eat?", "I had a fight with my brother."),
    (ONE, (), "Good morning! Shall I make it brighter?", "I hardly slept."),
    (NOBODY, FAR, "I'm glad you told me that.", "I'm just so tired of all this."),
    (ONE + AWAY, HALL, "That sounds hard.", "My boss didn't even say thank you."),
    (NOBODY, (), "There, a softer light for you.", "I got the job, you know."),
    (ONE, FAR, "Welcome home.", "The train was late again, two hours."),
    (NOBODY, HALL, "How was the exam?", "I don't want to go back there."),
    (ONE + AWAY, (), "I'm here if you want to talk.", "I miss my mum."),
    (NOBODY, FAR, "You've been quiet tonight.", "My dog is ill."),
    (ONE, HALL, "Was the walk nice?", "I met somebody I used to know."),
    (ONE + AWAY, FAR, "That was a big sigh. Everything all right?", "I spent the whole day on one stupid table."),
    (NOBODY, (), "Your tea must be cold by now.", "I can't concentrate today."),
    (ONE, FAR, "I like it when you sing.", "I used to be in a choir."),
    (NOBODY, HALL, "Did you have fun last night?", "My head hurts."),
    (ONE + AWAY, (), "Don't be too hard on yourself.", "I said something really stupid to her."),
    (ONE, FAR, "You're early today!", "They sent us all home."),
    (NOBODY, HALL, "Is something wrong?", "It's my birthday and nobody called."),
    (ONE, (), "You did well today.", "I'm a bit proud of it, to be honest."),
)


def phone(*mine):
    return tuple((at, "voice A", words) for at, words in zip((24, 15, 8), mine))


def asked(words):
    return ((19, "voice A", "Hi, Marco."), (8, "voice B", words))


# Around the same twenty sentences: in view, what was said before the lamp's words, the lamp's words.
ELSEWHERE = (
    (TWO, asked("You look finished. What's up?"), "There, a bit warmer."), (TWO, asked("Why is Anna cross with you?"), "It's three o'clock."),
    (ONE + AWAY, phone("Hi, it's me.", "No, I'm still at work.", "Because I'm upset."), "Shall I dim the light?"), (TWO, asked("Coffee? You look like you need one."), "Good morning!"),
    (ONE + AWAY, phone("Yes, I can talk.", "No, not really.", "I don't know why."), "Is that a new mug?"), (TWO, asked("And, did they like the drawings?"), "It's getting late."),
    (TWO + AWAY, asked("So, any news from them?"), "How about a sip of water?"), (TWO, asked("Where have you been? We started without you."), "Hello, you two."),
    (ONE + AWAY, phone("Hello, Doctor.", "Yes, since Tuesday.", "The clinic, yes."), "I've set it for seven."), (TWO, asked("You're so quiet. What is it?"), "The air is a bit dry."),
    (TWO, asked("You're leaving already? How come?"), "Want to hear a joke?"), (TWO + AWAY, asked("What took you so long downstairs?"), "Your timer is done."),
    (TWO, asked("What did you do all day?"), "Is it too bright for you?"), (TWO, asked("Is the report ready?"), "What's that you're drawing?"),
    (TWO, asked("How come you know this piece?"), "I like that song."), (TWO, asked("Are you coming to lunch?"), "Your tea must be cold by now."),
    (ONE + AWAY, phone("Hey. Are you busy?", "No, with Julia.", "It's bad, really."), "There, softer."), (ONE + AWAY, phone("Hi, love.", "No, I'm at home already.", "I know, it's only two."), "Hi, you're back!"),
    (TWO, asked("Why the long face?"), "Shall I play something quiet?"), (TWO, asked("Did you make this yourself?"), "It's ten past four."),
)
AFTER = (
    (TWO, TABLE, "There, a bit warmer.", 5, "voice B", "They want it in blue."), (TWO, (), "Ten minutes, starting now.", 6, "voice A", "Marco, can you get the plates?"),
    (ONE + AWAY, (), "It'll be sunny all weekend.", 9, "voice A", "Hello, this is Anna, I'm calling about the flat."), (TWO, TABLE, "Good morning, you two.", 30, "voice A", "Did you bring the keys?"),
    (ONE, (), "Your timer is done.", 40, "somebody", "And that was the news. Now the weather."), (TWO + AWAY, (), "I've set it for seven.", 75, "voice B", "Do you still have my umbrella?"),
    (TWO, TABLE, "It's getting late.", 4, "voice B", "Then we send it tomorrow."), (TWO, (), "I like that song.", 12, "voice A", "Sit here, there's more room."),
    (ONE + AWAY, (), "The air is a bit dry.", 120, "voice A", "Hi, yes, I can hear you now."), (TWO, TABLE, "Hello, you two.", 180, "voice A", "What time does your train leave?"),
)
HERS = (("Oh, hi! You're back. Was it smoky in here, or was that just me?", "Hey, Lamp. I'm back.", "It was a long day."),
        ("Oh no. What happened?", "Hey Lamp, I think I messed up at work today.", "I forgot an important meeting."))


FRESH_TALKS = (
    (NOBODY, FAR, "How are you feeling?", "I've been arguing with the bank all morning."),
    (ONE, HALL, "It's good to see you.", "Nobody told me the lift was broken."),
    (ONE + AWAY, FAR, "Shall I put the light a bit lower?", "I had to say goodbye to a friend today."),
    (NOBODY, (), "Did it go the way you hoped?", "I just want to sleep."),
    (ONE + AWAY, HALL, "I'm sorry to hear that.", "It was my fault, really."),
    (ONE, FAR, "You're smiling!", "My son took his first steps."),
    (NOBODY, HALL, "It's quiet without you here.", "The hospital kept me waiting for hours."),
    (ONE, (), "Is your cold any better?", "I burned the rice again."),
    (ONE + AWAY, FAR, "I've been thinking about your garden.", "I lost my keys and my temper."),
    (NOBODY, FAR, "Hello again!", "I ran into my old teacher."),
)
FRESH_ELSEWHERE = (
    (TWO, asked("You sound annoyed. What happened?"), "It's a quarter past two."), (TWO, asked("Why are you out of breath?"), "Hello, you two."),
    (ONE + AWAY, phone("Hi, Mum.", "Yes, I'm on my way home.", "No, a bit sad."), "Is it too bright for you?"), (TWO, asked("Shall we go out tonight?"), "Your timer is done."),
    (ONE + AWAY, phone("Hello, it's Tom.", "Yes, about the car.", "I should tell you something."), "Would you like some music?"), (TWO, asked("What are you grinning about?"), "The air is a bit dry."),
    (TWO + AWAY, asked("Where were you all afternoon?"), "Did you sleep well?"), (TWO, asked("What's that smell?"), "It'll rain later."),
    (TWO, asked("How was your morning?"), "What are you two building?"), (ONE + AWAY, phone("Hey, guess what.", "No, better.", "At the station, just now."), "There, a bit warmer."),
)


def case(view, before, own, ago, who, words):
    return view, tuple((at + ago, by, line) for at, by, line in before), own, ago, who, words, ()


def cases():
    alone = lambda every: [one for one in every if not one[6] and all(at > one[3] for at, *_ in one[1])]  # noqa: E731
    yield "told, 3 s", [case(view, before, own, 3, "voice A" if at % 2 else "somebody", words) for at, (view, before, own, words) in enumerate(TALKS)]
    yield "told, 15 s", [case(view, before, own, 15, "voice A" if at % 2 else "somebody", words) for at, (view, before, own, words) in enumerate(TALKS)]
    yield "elsewhere", [case(view, before, own, 4, "voice A", talk[3]) for (view, before, own), talk in zip(ELSEWHERE, TALKS)]
    yield "fresh told", [case(view, before, own, 3 + 3 * at, "somebody" if at % 2 else "voice A", words) for at, (view, before, own, words) in enumerate(FRESH_TALKS)]
    yield "fresh elsewhere", [case(view, before, own, 3 + at % 4, "voice A", talk[3]) for at, ((view, before, own), talk) in enumerate(zip(FRESH_ELSEWHERE, FRESH_TALKS))]
    yield "answers", [one for one in (*count.REPLY, *answers.NEW_REPLY, *answers.FRESH_REPLY) if not one[6]]
    yield "others", alone((*count.OTHER, *answers.NEW_OTHER, *answers.FRESH_OTHER))
    yield "after", [case(*one) for one in AFTER]
    yield "hers", [case(NOBODY, (*FAR, (6, "somebody", first)), own, ago, "somebody", words) for own, first, words in HERS for ago in (2, 3, 4, 5, 7, 9, 12, 15, 18, 20)]


def told(one, way):
    if way == "old":
        return answers.told(one)
    view, before, own, ago = one[:4]
    last = min((said for said in before if said[1] != "you"), default=None)
    whose = ""
    if last:
        at, who, words = last
        whose = f'You spoke to {who}, who had said to you: "{words}"\n' if "Lamp" in words else f'The last words before yours were not for you. {at - ago} s before you spoke, {who} said: "{words}"\n'
    stands = AWAY if AWAY in view else ""
    return f'{count.told(one, "now")}\n\nYou had said, {ago} s ago: "{own}"\n{whose}{stands}Were the words just said said to you?'


def main(argv):
    kinds = dict(cases())
    if argv == ["dry"]:
        print(NEW, told(kinds["told, 15 s"][0], "new"), told(kinds["elsewhere"][1], "new"), sep="\n\n")
        print({kind: len(every) for kind, every in kinds.items()})
        return
    url, key = os.environ["LOOK_READ_URL"], os.environ["LOOK_READ_KEY"]
    asks = [("new", kind, one) for again in range(count.ROUNDS) for kind, every in kinds.items() for one in every if not (again and kind == "hers")]
    rows, used, late, lost, took = [], [0, 0], 0, 0, []
    for at, (way, kind, one) in enumerate(asks):
        count.QUESTION = NEW if way == "new" else OLD
        began = time.monotonic()
        try:
            said, into, out = count.ask(url, key, told(one, way), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late, lost = late + 1, lost + 1
            print("left out:", way, kind, one[5], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            time.sleep(60)
            continue
        took.append(time.monotonic() - began)
        late, used[0], used[1] = 0, used[0] + into, used[1] + out
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        rows.append({"way": way, "kind": kind, "words": one[5], "ago": one[3], "said": said, "right": (word == "yes") == (kind not in ("elsewhere", "fresh elsewhere", "others", "after"))})
        print("ok " if rows[-1]["right"] else "BAD", way, kind.ljust(15), f"{one[3]:3} s", one[5].ljust(50), repr(said[:12]), flush=True)
    print("\n| | right |\n|---|---:|")
    for way, kind in dict.fromkeys((row["way"], row["kind"]) for row in rows):
        mine = [row["right"] for row in rows if (row["way"], row["kind"]) == (way, kind)]
        print(f"| {way}: {kind} | {sum(mine)} of {len(mine)} |")
    took.sort()
    if took:
        print(f"took {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten")
    print(f"calls {len(rows)}, left out {lost}, tokens in {used[0]}, out {used[1]}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
