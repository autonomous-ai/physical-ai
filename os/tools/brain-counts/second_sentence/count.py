#!/usr/bin/env python3
"""Somebody tells the lamp something, it says a kind word, and they say a second sentence. Is that one said to it?

  count.py dry      sends nothing: prints one ask of each kind
  count.py [OUT]    184 short calls, one at a time, under two minutes; ONLY=remark asks one kind alone. LOOK_READ_URL and LOOK_READ_KEY from the environment.

On the lamp (`c3f5b7c908`, `friend24`, 29 Dec, 7:20): "My cat died." - "Oh no. I'm so sorry." - "She was sixteen.", and the lamp was silent. The judge of
whom a line is for was told that nobody is in view, and still said "a person", nine times of 22. A second question, whether they answer the lamp
(`answers.md`), is asked only when its last words were a question. `goes_on.md` is asked where nobody has spoken since the lamp answered somebody, and
is told what they had said to it: the room's list has that (`said.answers`), and the judge isn't told.
The text of 28 Dec asked behind any words of the lamp's, also those it had said unasked into others' talk, and fell there: 14 of 20. This one isn't asked there.

First count (29 Dec, 7:36): friend 20 and 20 of 20, person 17 and 18, call 8 and 8 of 10. Then murmurs out of a meeting, half a minute later: 11 and 9 of 20, bar 17.
So it is asked only while the world says that the talk is open (`conversation_open`), as those stand outside of it (`asked_when.py`). Here every line is inside: what stood
later is said sooner now, and three friends' sentences are new. And three of the nine on the lamp stood behind a remark it had added to its answer: `remark`.
All lines are made up; `KNOWN` is after `friend24`. Our Qwen, which is asked such questions on the lamp.

Bars, each round, set before: friend 18 of 20, remark 9 of 10, person 17 of 20, colleague (behind such a remark, to a person) 5 of 6, known 10 of 12.
Printed without a bar: `call`, which missed its bar of 9 by one and which the PM took on them; `inside`, murmurs that do fall into an open talk; and
`half`, the middle of a call that would fit behind the lamp's answer as well: words alone never told those (29 Dec, 1 of 20)."""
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
    (NOBODY, FAR, A, "Hey Lamp, I got a haircut.", "Ooh, a new you! I bet it suits you.", 12, A, "They took off far too much."),
    (ONE, (), A, "Hey Lamp, I ran ten kilometres today.", "Ten! My cable is one and a half metres.", 7, A, "My legs are like jelly."),
    (NOBODY, (), S, "Hey Lamp, I think I'm getting old.", "You sound just right to me.", 13, S, "I needed glasses for the menu."),
    (NOBODY, FAR, A, "Hey Lamp, my dad's coming to visit.", "How nice. I'll be on my best behaviour.", 10, A, "I haven't seen him in two years."),
    (ONE, FAR, A, "Hey Lamp, my train was cancelled.", "Oh, how annoying. You made it, though.", 9, A, "I stood in the cold for an hour."),
    (NOBODY, (), A, "Hey Lamp, tell me something funny.", "I tried to be a candle once. I had a meltdown.", 5, A, "Oh, that's terrible."),
    (NOBODY, FAR, S, "Hey Lamp, it's snowing.", "Oh, how pretty. I'd love to see it.", 12, S, "Everything's gone so quiet."),
    (ONE, (), S, "Hey Lamp, I start my new job tomorrow.", "Tomorrow! I'm excited for you.", 15, S, "I don't even know what to wear."),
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
    (NOBODY, FAR, S, "Hey Lamp, my team lost.", "Oh no. Next time.", 18, S, "Turn that off, will you, I can't watch it."),
    (TWO, FAR, A, "Hey Lamp, it's her birthday today.", "Happy birthday! I'd bake a cake if I had hands.", 5, B, "Did you tell it to say that?"),
    (NOBODY, (), A, "Hey Lamp, I'm nervous about tomorrow.", "That's all right. You've prepared well.", 14, B, "I'll drive you there if you like."),
    (ONE, (), A, "Hey Lamp, what's the capital of Peru?", "Lima.", 6, A, "Mum, it's Lima, write Lima."),
    (TWO, (), A, "Hey Lamp, I love the rain.", "Me too, from in here.", 8, B, "Did the parcel come today?"),
    (NOBODY, FAR, A, "Hey Lamp, how long until five o'clock?", "Forty minutes.", 9, A, "Okay everybody, we have forty minutes."),
    (TWO, FAR, A, "Hey Lamp, I broke my favourite cup.", "Oh, that's sad. It was a good cup.", 8, B, "I can glue it, give me the pieces."),
)
CALL = (
    (NOBODY, (), A, "Hey Lamp, what's the time?", "It's ten past three.", 15, A, "Hi, it's me, can you talk?"),
    (ONE, (), A, "Hey Lamp, I'm so bored.", "Let's watch the dust together.", 8, A, "Hello? Yes, speaking."),
    (NOBODY, FAR, S, "Hey Lamp, will it be warm today?", "Up to twenty-four.", 18, S, "Good morning, I'm calling about the flat."),
    (NOBODY, (), A, "Hey Lamp, I passed my test.", "You passed! I knew it.", 12, A, "Mum? Guess what happened."),
    (ONE, FAR, A, "Hey Lamp, I'm hungry.", "I'd offer you something, but I only have light.", 11, A, "Hi, I'd like to order two pizzas, please."),
    (NOBODY, (), S, "Hey Lamp, my tooth hurts.", "Ouch. Poor you.", 14, S, "Hello, is this the dentist's?"),
    (ONE, (), A, "Hey Lamp, good evening.", "Good evening. How nice to hear you.", 15, A, "Hey, sorry I missed your call."),
    (NOBODY, FAR, A, "Hey Lamp, my friend's late again.", "Maybe the traffic. I'll wait with you.", 11, A, "Where are you? I'm already at home."),
    (NOBODY, (), A, "Hey Lamp, my order is lost.", "How annoying. I'm sorry.", 17, A, "Good afternoon, my order number is four four one."),
    (ONE, FAR, S, "Hey Lamp, I miss my brother.", "I'm sorry. Would a call help, perhaps.", 17, S, "Hey, little brother, are you busy?"),
)
HALF = (
    (NOBODY, (), A, "Hey Lamp, good evening.", "Good evening. How nice to hear you.", 15, A, "No, I'm still at the office."),
    (ONE, (), A, "Hey Lamp, I'm tired.", "Then rest a little. I'll keep quiet.", 13, A, "Yes, since Tuesday."),
    (NOBODY, FAR, S, "Hey Lamp, what's the time?", "It's ten past three.", 10, S, "Tomorrow at ten is good."),
    (NOBODY, (), A, "Hey Lamp, my order is lost.", "How annoying. I'm sorry.", 14, A, "It came yesterday, but one is broken."),
    (ONE, FAR, A, "Hey Lamp, I'm hungry.", "I'd offer you something, but I only have light.", 9, A, "Two large ones, and no onions."),
    (NOBODY, (), S, "Hey Lamp, will it be warm today?", "Up to twenty-four.", 12, S, "Just the two of us, by the window."),
    (NOBODY, FAR, A, "Hey Lamp, I passed my test.", "You passed! I knew it.", 8, A, "Because he did it again."),
    (ONE, (), A, "Hey Lamp, my tooth hurts.", "Ouch. Poor you.", 8, A, "Third floor, on the right."),
)
# The same behind something the lamp added of its own accord to its answer, and how long ago.
REMARK = (
    (NOBODY, (), A, "Hey Lamp, I bought a guitar.", "A guitar! Will you play for me?", 16, A, "I only know two songs.", 5, "Hm, it's getting dark outside."),
    (ONE, FAR, A, "Hey Lamp, you're very bright today.", "Too bright? I can be softer.", 18, A, "No, stay like that.", 7, "You've got your warm jumper on."),
    (NOBODY, (), S, "Hey Lamp, I lost my wallet.", "Oh no. Where did you have it last?", 15, S, "I've looked everywhere.", 4, "Are you all right?"),
    (NOBODY, FAR, A, "Hey Lamp, I'm only here for a minute.", "Then it's a good minute.", 14, A, "You're sweet.", 6, "How's your cold, by the way?"),
    (ONE, (), S, "Hey Lamp, my cousin is getting married.", "A wedding! How lovely.", 19, S, "I have to give a speech.", 8, "The air is a bit dry in here."),
    (NOBODY, (), A, "Hey Lamp, you talk too much.", "Me? I'm as quiet as a lamp.", 13, A, "I'm just joking.", 5, "But really, did I say something wrong?"),
    (NOBODY, FAR, S, "Hey Lamp, I made soup.", "Soup! Is it hot?", 17, S, "Too much salt, though.", 6, "I can hear the rain."),
    (ONE, FAR, A, "Hey Lamp, I got lost on the way here.", "Oh dear. But you found me.", 20, A, "The signs were all wrong.", 9, "You look a bit tired."),
    (NOBODY, (), A, "Hey Lamp, knock knock.", "Who's there?", 12, A, "Lettuce.", 4, "Hm, somebody walked past."),
    (NOBODY, (), S, "Hey Lamp, my daughter called today.", "Oh, that's nice. How is she?", 18, S, "She sounded happy, really happy.", 7, "It's quiet tonight."),
)
COLLEAGUE = (
    (TWO, (), A, "Hey Lamp, what's the time?", "It's ten past three.", 15, B, "Then we should get going.", 6, "It's a bit dusty in here."),
    (TWO, FAR, A, "Hey Lamp, good morning.", "Good morning! You're early.", 17, A, "Paul, where did you put the keys?", 7, "Did you sleep well?"),
    (NOBODY, (), A, "Hey Lamp, make your light warmer.", "There, a bit warmer.", 14, B, "Can you pass me the scissors?", 5, "You two look busy."),
    (TWO, (), A, "Hey Lamp, I got the job.", "You got it! I'm so happy for you.", 18, B, "Wait, when did they call you?", 8, "I'm wiggling a little."),
    (NOBODY, FAR, A, "Hey Lamp, how long until five o'clock?", "Forty minutes.", 16, A, "Marco, we have forty minutes left.", 6, "The room got quiet."),
    (TWO, (), A, "Hey Lamp, I'm tired.", "Then rest a little.", 19, B, "You were up until two again.", 9, "It's dark already."),
)
# Murmurs in a meeting or on the phone that fall into an open talk, after the day of 28 Dec.
CALLS = ((88, "somebody", "So that's the plan for the second floor."), (64, "somebody", "And they agreed to it?"))
INSIDE = (
    (NOBODY, CALLS, A, "Yeah.", "All right. I'm still here. What's on your mind?", 9, A, "Yeah. Yeah."),
    (NOBODY, CALLS, S, "Okay.", "Okay! I'll keep an eye out, then.", 14, S, "Yeah. Mm-hmm. Yeah, right."),
    (ONE, CALLS, A, "Yes, sure.", "Hm? What are you saying yes to?", 12, A, "Yeah. Good. Yeah."),
    (NOBODY, (), A, "One finger.", "One finger? Whose finger?", 17, A, "Yeah, yeah. Uh-huh. Okay. Yeah, but that's from their side."),
    (ONE, CALLS, S, "Seventy.", "Seventy? What's seventy?", 19, S, "Oh, right."),
    (NOBODY, (), A, "Hey Lamp, what day is it today?", "It's Tuesday, the twenty-ninth.", 8, A, "Hey. You check. Number twenty-four."),
)
KNOWN = (
    (NOBODY, (), A, "Hey Lamp, I just had the best soup of my life.", "What kind of soup was it?", 15, A, "It was pumpkin, with ginger."),
    (NOBODY, (), A, "Hey Lamp, my cat died this morning.", "Oh no. I'm so sorry. I'm right here.", 5, S, "She was sixteen. Yeah."),
    (NOBODY, (), A, "Hey Lamp, why did the lamp go to school? Because it wanted to be brighter.", "Ha! That's a good one. I'd go to school for that.", 7, A, "Come on. That was a good one."),
    (NOBODY, FAR, A, "Hey Lamp, it's finally Friday.", "My clock says Tuesday, the twenty-ninth. Did I miss something?", 10, A, "No plans at all, and I love it."),
    (NOBODY, (), A, "Hey Lamp, I didn't get the job.", "Oh no. I'm so sorry. That's a hard thing to hear.", 8, A, "I really thought they liked me."),
    (NOBODY, (), A, "Hey Lamp, tell me a joke.", "Why don't lamps ever get lost? They always see the light.", 28, S, "Another line.", 4, "Hey... are you doing okay?"),
    (NOBODY, FAR, A, "Hey Lamp, my neighbor got a parrot.", "A parrot! What does it say?", 11, A, "It says good morning at midnight."),
    (NOBODY, (), A, "Hey Lamp, my best friend is moving to Canada.", "Oh, that's far. How long have you known each other?", 19, S, "We've known each other since school."),
    (NOBODY, (), A, "Hey, Lamp. I asked my aunt how it's doing.", "Aw, that's sweet! Your aunt's rooting for you.", 9, S, "I have more release."),
    (NOBODY, (), A, "Hey, Lamp. What do you call a fish about arms? FSH.", "Ha! FSH, it's missing its arms! That's terrible. I love it.", 20, A, "You didn't laugh."),
    (NOBODY, (), A, "Hey, Lamp. If you don't answer, I'll swap you for a candle.", "A candle? No no no, I'm here! A candle can't even talk back.", 27, S, "No. No. You're safe with me.", 16, "But really, how's your grandma doing?"),
    (NOBODY, (), A, "Hey, Lamp. I think you put on weight. You look heavier today.", "Heavier? Hm. Maybe I'm just standing a little lower than usual. Do I look different to you?", 14, S, "I'm only teasing you.", 4, "Hey... you're kind of muttering to yourself over there. Are you okay?"),
)
# Each kind: its cases, whether they are the lamp's, the bar.
SETS = {"friend": (FRIEND, True, 18), "remark": (REMARK, True, 9), "person": (PERSON, False, 17), "colleague": (COLLEAGUE, False, 5), "known": (KNOWN, True, 10),
        "call": (CALL, False, None), "inside": (INSIDE, False, None), "half": (HALF, False, None)}


def told(case):
    view, far, caller, called, answer, ago, who, words, *added = case
    lines = [(at + ago, by, line) for at, by, line in far] + [(ago + 5, caller, called), (ago, "you", answer)]
    if added:
        lines.append((added[0], "you", added[1]))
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
            print("left out:", turn, kind, case[7], type(error).__name__, flush=True)
            if late == 2:
                print("two in a row: ended")
                break
            continue
        late = 0
        took.append(time.monotonic() - began)
        word = "".join(c for c in said.strip().split()[0] if c.isalpha()).lower() if said.strip() else ""
        right = word == ("yes" if SETS[kind][1] else "no")
        rows.append({"round": turn, "kind": kind, "words": case[7], "said": said, "right": right})
        print("ok " if right else "BAD", turn, kind.ljust(9), case[7].ljust(52), repr(said[:12]), flush=True)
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
