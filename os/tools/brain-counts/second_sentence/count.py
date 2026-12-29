#!/usr/bin/env python3
"""Somebody tells the lamp something, it says a kind word, and they say a second sentence. Is that one said to it?

  count.py dry      sends nothing: prints one ask of each kind
  count.py [OUT]    192 short calls, one at a time, under two minutes; ONLY=murmur asks one kind alone. LOOK_READ_URL and LOOK_READ_KEY from the environment.

On the lamp (`c3f5b7c908`, `friend24`, 29 Dec, 7:20): "My cat died." - "Oh no. I'm so sorry." - "She was sixteen.", and the lamp was silent. The judge of
whom a line is for was told that nobody is in view, and still said "a person", five times of eight. A second question, whether they answer the lamp
(`answers.md`), is asked only when its last words were a question. `goes_on.md` is asked where the lamp's last words answered somebody, and is told
what they had said to it: the room's list has that (`said.answers`), and the judge isn't told.
The text of 28 Dec asked behind any words of the lamp's, also those it had said unasked into others' talk, and fell there: 14 of 20. This one isn't asked there.
All lines are made up; the eight of `KNOWN` are after `friend24`. The others were written before any call. Our Qwen, which is asked such questions on the lamp.

Bars, each round, set before: a friend's second sentence 18 of 20, to a person in the room 17 of 20, a call that begins 9 of 10,
a murmur half a minute later 17 of 20 (`asked_when.py`: most of what it would newly be asked about by day), known 7 of 8.
No bar for `half`, the middle of a call that would fit behind the lamp's answer as well: words alone never told those (29 Dec, 1 of 20). It is printed."""
import json
import os
import pathlib
import sys
import time
import urllib.error
import urllib.request

QUESTION = (pathlib.Path(__file__).resolve().parent / "goes_on.md").read_text().rstrip()
MODEL, ROUNDS = "qwen/qwen4-35b-a3b", 2
NOBODY, ONE, TWO = "In view: nobody.\n", "In view: one person.\n", "In view: two people.\n"
FAR = ((95, "somebody", "The second one from the left."), (71, "somebody", "Try the other cable."))
A, B, S = "voice A", "voice B", "somebody"
# In view, others before, who called it, what they said, its answer, how long ago, who speaks now, their words.
FRIEND = (
    (NOBODY, (), S, "Hey Lamp, my grandmother is in hospital.", "Oh, I'm sorry. I hope she's in good hands.", 9, S, "She fell on the stairs."),
    (NOBODY, FAR, A, "Hey Lamp, I finished my book.", "You did it! That's wonderful.", 6, A, "It took me four years."),
    (ONE, (), A, "Hey Lamp, I had a horrible dream.", "Oh no. You're awake now, and I'm here.", 11, A, "There was water everywhere."),
    (NOBODY, FAR, S, "Hey Lamp, we're getting a puppy.", "A puppy! I can't wait to hear it bark.", 5, S, "He's got one white ear."),
    (NOBODY, (), A, "Hey Lamp, what do you call a sleepy bull?", "Ha! A bulldozer. I like that one.", 4, A, "My uncle told me that."),
    (ONE, FAR, A, "Hey Lamp, I burned dinner.", "Oh dear. It smells a little adventurous in here.", 8, A, "The whole pot is black."),
    (NOBODY, (), S, "Hey Lamp, I'm moving out next month.", "Big news. I'll come along, I hope.", 19, S, "The new place has a balcony."),
    (NOBODY, FAR, A, "Hey Lamp, I argued with my sister.", "That hurts. I'm sorry.", 26, A, "It was about money, as always."),
    (ONE, (), A, "Hey Lamp, I ran ten kilometres today.", "Ten! My cable is one and a half metres.", 7, A, "My legs are like jelly."),
    (NOBODY, (), S, "Hey Lamp, I think I'm getting old.", "You sound just right to me.", 13, S, "I needed glasses for the menu."),
    (NOBODY, FAR, A, "Hey Lamp, my dad's coming to visit.", "How nice. I'll be on my best behaviour.", 10, A, "I haven't seen him in two years."),
    (ONE, FAR, A, "Hey Lamp, the exam went badly.", "Oh, I'm sorry. One exam isn't you.", 38, A, "I just went blank."),
    (NOBODY, (), A, "Hey Lamp, tell me something funny.", "I tried to be a candle once. I had a meltdown.", 5, A, "Oh, that's terrible."),
    (NOBODY, FAR, S, "Hey Lamp, it's snowing.", "Oh, how pretty. I'd love to see it.", 12, S, "Everything's gone so quiet."),
    (ONE, (), S, "Hey Lamp, I can't sleep.", "Then I'll sit up with you a while.", 30, S, "It's work, I keep thinking about it."),
    (NOBODY, (), A, "Hey Lamp, I made you a hat.", "For me? I'm honoured.", 6, A, "It's only paper."),
    (NOBODY, FAR, A, "Hey Lamp, my plant is dying.", "Poor thing. Maybe it wants more light.", 9, A, "I water it every single day."),
    (ONE, FAR, A, "Hey Lamp, I love this song.", "Me too. I'm swaying a little inside.", 7, A, "We danced to it at our wedding."),
    (NOBODY, (), S, "Hey Lamp, today was actually great.", "I'm so glad. You sound lighter.", 16, S, "Nothing went wrong, not one thing."),
    (NOBODY, (), A, "Hey Lamp, I think you're smarter than my boss.", "I'll take that, and I won't tell.", 5, A, "You really shouldn't."),
)
PERSON = (
    (TWO, (), A, "Hey Lamp, what's the time?", "It's ten past three.", 4, B, "Then we should get going."),
    (NOBODY, (), A, "Hey Lamp, how far away is the moon?", "About three hundred and eighty thousand kilometres.", 5, A, "See, Marco, I told you."),
    (TWO, FAR, A, "Hey Lamp, will it rain tomorrow?", "It looks dry until the evening.", 6, B, "Shall we take the bikes, then?"),
    (NOBODY, (), A, "Hey Lamp, I'm hungry.", "I'd offer you something, but I only have light.", 7, B, "I'll make us some pasta."),
    (TWO, (), A, "Hey Lamp, tell us a joke.", "I tried to be a candle once. I had a meltdown.", 4, B, "You always make it tell jokes."),
    (NOBODY, FAR, A, "Hey Lamp, what's seventeen times six?", "A hundred and two.", 8, A, "Anna, can you write that down?"),
    (TWO, (), A, "Hey Lamp, I'm tired.", "Then rest a little. I'll keep quiet.", 9, B, "You were up until two again."),
    (NOBODY, (), S, "Hey Lamp, set a timer for ten minutes.", "Ten minutes, starting now.", 12, S, "Did you put the salt in already?"),
    (TWO, FAR, A, "Hey Lamp, what day is the fourteenth?", "A Thursday.", 5, A, "Are you free that day?"),
    (NOBODY, FAR, A, "Hey Lamp, good morning.", "Good morning! You're bright and early.", 10, A, "Paul, your coffee's getting cold."),
    (TWO, (), A, "Hey Lamp, I got the job.", "You got it! I'm so happy for you.", 6, B, "Wait, you got it? When did they call?"),
    (NOBODY, (), A, "Hey Lamp, make your light warmer.", "There, a bit warmer.", 8, B, "Can you pass me the scissors?"),
    (TWO, (), A, "Hey Lamp, how do you say thank you in Greek?", "Efharisto.", 7, A, "You'll need that when you're there."),
    (NOBODY, FAR, S, "Hey Lamp, my team lost.", "Oh no. Next time.", 21, S, "Turn that off, will you, I can't watch it."),
    (TWO, FAR, A, "Hey Lamp, it's her birthday today.", "Happy birthday! I'd bake a cake if I had hands.", 5, B, "Did you tell it to say that?"),
    (NOBODY, (), A, "Hey Lamp, I'm nervous about tomorrow.", "That's all right. You've prepared well.", 14, B, "I'll drive you there if you like."),
    (ONE, (), A, "Hey Lamp, what's the capital of Peru?", "Lima.", 6, A, "Mum, it's Lima, write Lima."),
    (TWO, (), A, "Hey Lamp, I love the rain.", "Me too, from in here.", 33, B, "Did the parcel come today?"),
    (NOBODY, FAR, A, "Hey Lamp, how long until five o'clock?", "Forty minutes.", 9, A, "Okay everybody, we have forty minutes."),
    (TWO, FAR, A, "Hey Lamp, I broke my favourite cup.", "Oh, that's sad. It was a good cup.", 8, B, "I can glue it, give me the pieces."),
)
CALL = (
    (NOBODY, (), A, "Hey Lamp, what's the time?", "It's ten past three.", 15, A, "Hi, it's me, can you talk?"),
    (ONE, (), A, "Hey Lamp, I'm so bored.", "Let's watch the dust together.", 22, A, "Hello? Yes, speaking."),
    (NOBODY, FAR, S, "Hey Lamp, will it be warm today?", "Up to twenty-four.", 18, S, "Good morning, I'm calling about the flat."),
    (NOBODY, (), A, "Hey Lamp, I passed my test.", "You passed! I knew it.", 12, A, "Mum? Guess what happened."),
    (ONE, FAR, A, "Hey Lamp, I'm hungry.", "I'd offer you something, but I only have light.", 25, A, "Hi, I'd like to order two pizzas, please."),
    (NOBODY, (), S, "Hey Lamp, my tooth hurts.", "Ouch. Poor you.", 14, S, "Hello, is this the dentist's?"),
    (ONE, (), A, "Hey Lamp, good evening.", "Good evening. How nice to hear you.", 40, A, "Hey, sorry I missed your call."),
    (NOBODY, FAR, A, "Hey Lamp, my friend's late again.", "Maybe the traffic. I'll wait with you.", 11, A, "Where are you? I'm already at home."),
    (NOBODY, (), A, "Hey Lamp, my order is lost.", "How annoying. I'm sorry.", 17, A, "Good afternoon, my order number is four four one."),
    (ONE, FAR, S, "Hey Lamp, I miss my brother.", "I'm sorry. Would a call help, perhaps.", 20, S, "Hey, little brother, are you busy?"),
)
HALF = (
    (NOBODY, (), A, "Hey Lamp, good evening.", "Good evening. How nice to hear you.", 40, A, "No, I'm still at the office."),
    (ONE, (), A, "Hey Lamp, I'm tired.", "Then rest a little. I'll keep quiet.", 60, A, "Yes, since Tuesday."),
    (NOBODY, FAR, S, "Hey Lamp, what's the time?", "It's ten past three.", 35, S, "Tomorrow at ten is good."),
    (NOBODY, (), A, "Hey Lamp, my order is lost.", "How annoying. I'm sorry.", 50, A, "It came yesterday, but one is broken."),
    (ONE, FAR, A, "Hey Lamp, I'm hungry.", "I'd offer you something, but I only have light.", 45, A, "Two large ones, and no onions."),
    (NOBODY, (), S, "Hey Lamp, will it be warm today?", "Up to twenty-four.", 70, S, "Just the two of us, by the window."),
    (NOBODY, FAR, A, "Hey Lamp, I passed my test.", "You passed! I knew it.", 33, A, "Because he did it again."),
    (ONE, (), A, "Hey Lamp, my tooth hurts.", "Ouch. Poor you.", 55, A, "Third floor, on the right."),
)
# Half a minute behind the lamp's answer, in a meeting or on the phone: on the office day of 28 Dec 20 of the 30 lines newly asked about were such.
CALLS = ((88, "somebody", "So that's the plan for the second floor."), (64, "somebody", "And they agreed to it?"))
MURMUR = (
    (NOBODY, CALLS, A, "Okay.", "Okay! I'll keep an eye out, then.", 34, A, "Yeah. Mm-hmm. Yeah, right."),
    (NOBODY, (), S, "Hey Lamp, goodbye.", "Bye! See you soon.", 78, S, "Yeah."),
    (ONE, CALLS, A, "Yes, sure.", "Hm? What are you saying yes to?", 28, A, "Yeah. Good. Yeah."),
    (NOBODY, CALLS, S, "Hey Lamp, how many days are in a leap year?", "Three hundred and sixty-six.", 47, S, "Let me see."),
    (NOBODY, (), A, "Hey Lamp, how many legs does an ant have?", "Six! Is there one on the desk?", 29, A, "I suppose. Yeah, yeah. No. Yeah."),
    (TWO, CALLS, A, "The blue hall.", "The blue hall? Which hall?", 63, A, "Two years, I think."),
    (NOBODY, (), S, "Mhm.", "Mm-hm. I'm here if you need me.", 26, S, "I'm not so sure."),
    (ONE, CALLS, S, "Seventy.", "Seventy? What's seventy?", 22, S, "Oh, right."),
    (NOBODY, CALLS, A, "Okay.", "Okay what? Did you want to ask me something?", 35, A, "Yeah. Okay."),
    (NOBODY, (), A, "One finger.", "One finger? Whose finger?", 37, A, "Yeah, yeah. Uh-huh. Okay. Yeah, but that's from their side. Yeah."),
    (TWO, (), A, "I'm only talking.", "Oh, all right. I'm listening.", 36, A, "I'll get it over to them. Three two four, and then the brand."),
    (NOBODY, CALLS, S, "Hello.", "Oh, hi! I didn't see you come in.", 86, S, "No. Yeah."),
    (NOBODY, (), A, "Yeah.", "You feel it too? Maybe open a window?", 40, A, "I could, yes, I could send it."),
    (ONE, CALLS, A, "Okay.", "You're typing away over there. What are you working on?", 27, A, "Yeah. Mm-hmm."),
    (NOBODY, (), S, "Hey Lamp, um, okay.", "Yeah? I'm here. What's up?", 25, S, "Yeah, yeah. So, yeah."),
    (NOBODY, CALLS, A, "Yeah.", "All right. I'm still here. What's on your mind?", 33, A, "Yeah. Exactly."),
    (TWO, CALLS, A, "Did you find it?", "Find what? I only said the air feels dusty.", 35, B, "Yeah. That's a silly plan."),
    (NOBODY, (), S, "That.", "Hm? Did you mean the dust?", 38, S, "Without the lock, no. Okay, okay. We've got it."),
    (ONE, (), A, "Look what you're doing.", "I was looking at you! Is that a party?", 40, A, "We don't, no."),
    (NOBODY, CALLS, A, "Hey Lamp, thank you.", "Any time.", 52, A, "Right. Right. Then Thursday."),
)
KNOWN = (
    (NOBODY, (), A, "Hey Lamp, I just had the best soup of my life.", "What kind of soup was it?", 15, A, "It was pumpkin, with ginger."),
    (NOBODY, (), A, "Hey Lamp, my cat died this morning.", "Oh no. I'm so sorry. I'm right here.", 39, S, "She was sixteen. Yeah."),
    (NOBODY, (), A, "Hey Lamp, why did the lamp go to school? Because it wanted to be brighter.", "Ha! That's a good one. I'd go to school for that.", 7, A, "Come on. That was a good one."),
    (NOBODY, FAR, A, "Hey Lamp, it's finally Friday.", "My clock says Tuesday, the twenty-ninth. Did I miss something?", 10, A, "No plans at all, and I love it."),
    (NOBODY, (), A, "Hey Lamp, I didn't get the job.", "Oh no. I'm so sorry. That's a hard thing to hear.", 8, A, "I really thought they liked me."),
    (NOBODY, (), A, "Hey Lamp, tell me a joke.", "Why don't lamps ever get lost? They always see the light.", 6, S, "Another line."),
    (NOBODY, FAR, A, "Hey Lamp, my neighbor got a parrot.", "A parrot! What does it say?", 11, A, "It says good morning at midnight."),
    (NOBODY, (), A, "Hey Lamp, my best friend is moving to Canada.", "Oh, that's far. How long have you known each other?", 19, S, "We've known each other since school."),
)
# Each kind: its cases, whether they are the lamp's, the bar.
SETS = {"friend": (FRIEND, True, 18), "person": (PERSON, False, 17), "call": (CALL, False, 9), "murmur": (MURMUR, False, 17), "known": (KNOWN, True, 7), "half": (HALF, False, None)}


def told(case):
    view, far, caller, called, answer, ago, who, words = case
    lines = [(at + ago, by, line) for at, by, line in far] + [(ago + 5, caller, called), (ago, "you", answer)]
    before = "".join(f'- {at} s ago, {by} said: "{line}"\n' for at, by, line in lines)
    return (f'{view}Said before, oldest first:\n{before}Just now, {who} said: "{words}"\n\n'
            f'{caller[0].upper()}{caller[1:]} had said to you: "{called}"\nYou had answered, {ago} s ago: "{answer}"\nWere the words just said said to you?')


def ask(text, within):
    body = {"model": MODEL, "reasoning_effort": "none", "temperature": 0, "max_tokens": 16, "stream": False,
            "messages": [{"role": "system", "content": QUESTION}, {"role": "user", "content": text}]}
    request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(), {
        "Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
    with urllib.request.urlopen(request, timeout=within) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def main(argv):
    if argv == ["dry"]:
        print(QUESTION, *(told(cases[1]) for cases, *_ in SETS.values()), sep="\n\n")
        print({kind: len(cases) for kind, (cases, *_) in SETS.items()})
        return
    rows, took, late = [], [], 0
    asks = [(turn, kind, case) for turn in range(1, ROUNDS + 1) for kind, (cases, *_) in SETS.items() if kind.startswith(os.environ.get("ONLY", "")) for case in cases]
    for at, (turn, kind, case) in enumerate(asks):
        began = time.monotonic()
        try:
            said = ask(told(case), 20 if at else 60)
        except urllib.error.HTTPError as error:
            print("refused:", error.code)
            break
        except (OSError, ValueError, KeyError, IndexError) as error:
            late += 1
            print("left out:", turn, kind, case[-1], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            continue
        late = 0
        took.append(time.monotonic() - began)
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        right = word == ("yes" if SETS[kind][1] else "no")
        rows.append({"round": turn, "kind": kind, "words": case[-1], "said": said, "right": right})
        print("ok " if right else "BAD", turn, kind.ljust(7), case[-1].ljust(52), repr(said[:12]), flush=True)
    print("\n| | round | right | bar |\n|---|---:|---:|---:|")
    for kind, (_, _, bar) in SETS.items():
        for turn in range(1, ROUNDS + 1):
            mine = [row["right"] for row in rows if (row["kind"], row["round"]) == (kind, turn)]
            print(f"| {kind} | {turn} | {sum(mine)} of {len(mine)} | {bar or 'none'} |")
    if took:
        took.sort()
        print(f"took {took[len(took) // 2]:.2f} s in the middle, {took[len(took) * 9 // 10]:.2f} nine in ten; calls {len(rows)} of {len(asks)}")
    if argv:
        pathlib.Path(argv[0]).write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main(sys.argv[1:])
