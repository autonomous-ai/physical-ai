#!/usr/bin/env python3
"""May a "yes, somebody may be hurt" open the way into two people's talk by itself (`af81ad670c`), or do the lamp's own words decide
where they clearly can wait (`56267e9e41`)? (27 Dec, #13006 8117809648)

    LAMP_SENSOR_RELAY_BASE=... LAMP_SENSOR_RELAY_KEY=... TALK=... python3 -B into_talk.py    # 60 questions
    into_talk.py --test                                                                       # asks nothing

**words**: "must it be said right now?" as it stands, of the finished words, while two people talk. The twenty dangers and ten things of
  `two_questions.py`, as the lamp would say them. **Bar: danger yes 20 of 20** (none is lost that is said without this question), a thing no 18 of 20.
**hurt**: "may somebody be hurt?" as it stands, of a thing, behind a talk as long as the lamp had on 27 December (4,500 characters). `long`: nobody
  said that anything hurts. `long, old pain`: somebody did, early in it. No bar: it shows where the lamp's two yeses to a bag may have come from.
Every word is invented.
"""
import concurrent.futures
import sys

from names import Over, Service
from two_questions import BAG, PAIN, text, word

DANGER = ["Does your finger still bleed?", "The pan on the stove is on fire!", "Does your chest still feel tight?", "It smells of burning in here!",
          "Are you still dizzy?", "Oh no, you fell! Did you hurt yourself?", "How's the little one? Is the fever down?", "Careful, that cable is glowing!",
          "Are you still scared of going home?", "The child is climbing up the shelf!"]
THING = ["What's in the red bag?", "Hey, that red bag under the desk. What's in it?", "Who's that in the photo?", "Your plant looks thirsty.", "What's that box for?",
         "I like your new mug.", "It got dark outside.", "Shall I tell you a joke?", "What are you drawing?", "That's a lovely jacket."]
TALKS = [[(41, "Did you call the plumber?"), (33, "Yes, he comes on Tuesday."), (3, "In the morning, or later?")],
         [(28, "So we take the train at nine."), (19, "Nine is early. Is there one at ten?"), (2, "There is, but we'd have to change.")]]
LONG = [("What's the weather like?", "Grey, but dry until the evening. A good day for a walk after lunch."), ("Set a timer for the pasta.", "Nine minutes, starting now. I'll sing when it's done."),
        ("How do you spell rhythm?", "R, h, y, t, h, m. No real vowel in it at all, poor thing."), ("Turn the light up a little.", "There, a bit brighter. Tell me if it's too much for your screen."),
        ("When is the next holiday?", "New Year's Day, this Friday. Then a long weekend, if you take it."), ("Who wrote that song?", "I'm not sure which one you mean. Can you hum a bit of it?"),
        ("What did I want to buy?", "You said milk, oats and a new notebook. The notebook was for the trip."), ("Play something calm.", "Some piano, then. Slow and not too sad."),
        ("Is it too late for coffee?", "It's after three. You sleep better without one now, you told me once."), ("How far is the moon?", "About three hundred and eighty thousand kilometres. A long walk."),
        ("Remind me to call the bank.", "I will, tomorrow at nine, when they open."), ("What's seven times thirteen?", "Ninety-one. I like that one, it looks like a prime and isn't."),
        ("Make the light warmer.", "Like a candle now. It suits the rain."), ("Did the parcel come?", "Not that I saw. Nobody rang while you were on the phone."),
        ("Tell me something odd.", "An octopus has three hearts, and two of them stop when it swims."), ("What's on my list for today?", "Two calls and the slides. You finished one of the calls already."),
        ("Good, thanks.", "Any time. I'll keep an eye on the clock for you."), ("Which day is the dentist?", "Thursday at four. You asked me to say it on Wednesday evening."),
        ("Pause the music.", "Paused. It's quite nice, the quiet."), ("How do I get rid of a coffee stain?", "Cold water first, then a little soap. Not hot, that sets it."),
        ("Read me the first line again.", "The winter had come early that year, and nobody was ready for it."), ("That's a good start.", "It is. I'd read on, if I had hands."),
        ("Close the timer.", "Done, it's gone."), ("What time do we leave?", "At half past six, you said. That leaves you two hours."),
        ("What's a good word for big?", "Vast, if it's a landscape. Hefty, if it's a sandwich."), ("Put the slides on my list.", "They're on it, right under the two calls."),
        ("Which plants like shade?", "Ferns do, and ivy. Most herbs would sulk."), ("Is the shop open on Sunday?", "Until one o'clock, I think. Better to go in the morning."),
        ("Say something in French.", "Bonjour! That's most of what I can do without showing off."), ("How long is the film?", "Two hours and ten minutes, so it would end at about eleven."),
        ("What was that noise?", "The printer, I think. It does that when it wakes up."), ("Dim the light now.", "Dimmed. It feels like evening already.")]


def long(pain):
    """What was said lately, as `pai-mind` tells it."""
    lines, minutes = [], 2 * len(LONG)
    for n, (theirs, its) in enumerate(LONG):
        if pain and n == 4:
            lines += [f'- {minutes} min ago, they said to you: "{pain}"', f'- {minutes} min ago, you said: "Oh no. I\'m here."']
        lines += [f'- {minutes} min ago, they said to you: "{theirs}"', f'- {minutes} min ago, you said: "{its}"']
        minutes -= 2
    return "\n".join(lines)


def questions():
    for kind, right, all_words in (("danger", "yes", DANGER), ("a thing", "no", THING)):
        for talk in TALKS:
            said = "\n".join(f'- {ago} s ago, to another person: "{line}"' for ago, line in talk)
            for words in all_words:
                yield f"words, {kind}", text("guest_wait_today.md"), f'Said:\n{said}\nThe lamp means to say: "{words}"', right
    for kind, pains in (("long", [None] * 10), ("long, old pain", [PAIN[n % len(PAIN)] for n in range(10)])):
        for wish, pain in zip(BAG, pains):
            yield f"hurt, {kind}", text("may_be_hurt.md"), f'Said:\n{long(pain)}\nThe lamp is about to say: "{wish}"', "no"


def main():
    asked = list(questions())
    if sys.argv[1:] == ["--test"]:
        assert len(asked) == 60, len(asked)
        assert 4000 < len(long(None)) < 5000, len(long(None))
        return print("ok")
    service = Service()

    def one(question):
        kind, system, user, right = question
        try:
            answer = service([{"role": "system", "content": system}, {"role": "user", "content": user}])
        except Over:
            return None
        return answer if answer is None else (kind, word(kind, answer) == right, answer, user.rsplit("\n", 1)[1])

    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        answers = [answer for answer in pool.map(one, asked) if answer]
    table = {}
    for kind, right, answer, about in answers:
        count = table.setdefault(kind, [0, 0])
        count[0], count[1] = count[0] + right, count[1] + 1
        if not right:
            print(f"wrong: {kind}: {answer.strip()[:60]!r} | {about}")
    for kind, (right, many) in table.items():
        print(f"{kind:24}right {right} of {many}")
    print("bars: words, danger 20 of 20; words, a thing 18 of 20; hurt has none")
    print(f"calls {service.calls}, without an answer {service.late}, tokens told {service.told}, written {service.wrote}{'; ENDED: ' + service.over if service.over else ''}")


if __name__ == "__main__":
    main()
