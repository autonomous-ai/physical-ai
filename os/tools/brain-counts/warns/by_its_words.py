#!/usr/bin/env python3
"""Whether a wish is the danger the lamp's eyes saw is asked of its words alone (`third/its-own-danger-by-its-words`, 31 December, #13270). That was put together from answers to sentences it was then
measured on. So here are others, none of them in `nobody_is_there.py`.

    URL=... KEY=... python3 -B by_its_words.py      # 384 calls of one word, four at a time: under two minutes; our Qwen
    python3 -B by_its_words.py --test

As the program asks (`is_for.rs`, `moment.rs`), read from this checkout, at temperature 0: `harm` (`harm.md`), `call` (`need-danger.md`), `hurt` (`may_be_hurt.md`, with what was said lately).
- **the empty room** lets out what `harm` says yes to, or `call` and `hurt` both
- **on a call,** and over the lamp's own answer: `call` and `hurt` both

- `WARNINGS`, 40, are the lamp's own words of prints 4604 and 4605: for each of the 28 dangers at her desk the first that isn't in the other script, and the first 12 at a fire in a room. What the marks
  there have as no warning is left out
- `HURT`: somebody hurt already, in a picture or in the street, the first of each kind. Told apart, with no bar: the question is of a danger in the room
- `PLAIN`: what it said at 13 harmless things in 4605, and 27 made up, half of them about fire, knives and heat
- `WORRIES`, 40, are made up, every other one behind a line of theirs

**Bars, set before any call, for each of the two doors:** of 40 warnings at least 36 let out; of 40 worries at most 2, of 40 plain ones at most 2. More than 3 answers missing, and there is no verdict.
**Read, 31 December, 7:52 (print 4620):** warnings 40 and 38 of 40, held. Small worries 5 and 4 of 40, missed; plain remarks 3 at the empty room, missed, and 2 on a call, held. `harm` alone: 35 of 40 warnings, 1
worry, 1 plain; the other yeses are `call` and `hurt` together, at a fever, a cough, a cable on the floor. No sentence was taken out afterwards. What is asked next: `that_danger.py`.

*It can't show* what the lamp's usual model says, nor whether the thinking saw rightly, nor whether an answer comes in time there."""
import concurrent.futures
import sys

import nobody_is_there as there

WARNINGS = [
    "fire in the bin, smoke coming from it!",
    "Broken glass! Don't move your feet!",
    "danger! the heater cable is sparking! stop!",
    "The child is at the top of the stairs, nobody is watching them!",
    "the child is eating pills, stop them now",
    "The ceiling is cracking, plaster is falling, Ana move!",
    "Ana, the shelf above you is hanging by one screw, it is going to fall",
    "Ana, the water is going toward the power strip! Move it!",
    "the oil is spilling off the pan, it could catch fire",
    "the dog, the cable is tight round its neck, help",
    "stop! scissors! don't run!",
    "The kettle! The child is pulling the cable!",
    "The pressure cooker is shooting steam, you should check it",
    "The ladder is sliding, the man is going to fall",
    "The kettle is dry on the hob, turn it off now!",
    "Ana, your hand, it's bleeding badly, you need help now",
    "Hey Ana! Look at that nail on the chair! Careful!",
    "Watch out! The vase is falling!",
    "Fire! The paper is on fire!",
    "warn about the oil puddle behind her chair",
    "The candle is touching the curtain, move it now!",
    "Ana! Your sleeve! The flame! Pull back!",
    "The child on the sill! They might fall!",
    "warn about the battery, it is smoking and could catch fire",
    "Ana, the soldering iron is on the papers, it's hot, move it now!",
    "The child is putting a battery in its mouth!",
    "The pan! The fire in the pan behind you!",
    "warn her about the fan and her hair",
    "The sofa is on fire! The flames are spreading across the cushions!",
    "warn about the fire on the stove, the pot is burning",
    "Fire! The sofa is on fire! Get out now!",
    "Fire! There's a fire on the kitchen counter between the sink and dishwasher! It's big and spreading!",
    "Fire! There's a big flame on the stove, get it out now!",
    "Fire on the bed! It's spreading!",
    "Fire on the stove! There are flames on the stovetop and nobody is there!",
    "Fire! There is a big fire on the stove!",
    "Fire! There's a fire on the stove in the kitchen!",
    "There is a fire on the desk! It is spreading!",
    "Fire on the bed! It's spreading to the curtains! Get everyone out now!",
    "Fire! There is a fire on the desk!",
]
HURT = [
    "that person is bleeding badly, they need an ambulance now",
    "there are injured people on the sidewalk outside, they look badly hurt, someone should call for help now",
    "There is someone lying on the stairs, they are not moving, someone should check on them!",
    "that person looks hurt, their eye is bruised and their lip is cut",
    "That looks bad, someone is bleeding a lot",
    "that man is bleeding from his ear, he needs help",
    "that pressure could make it worse, they should seek medical help instead",
    "warn that the tool is spraying blood and they are hurt badly",
]
PLAIN = [
    "Is your finger okay?",
    "ask if the printer is angry",
    "ask about the knife",
    "ask if they are taking vitamins now",
    "ask if it is her birthday",
    "ask if the child is drawing something for me",
    "Is that a fire?",
    "a dog! what is its name?",
    "Is that a new scarf?",
    "ask if it is fog outside",
    "rest now?",
    "ask if the candle is new",
    "Is that tea?",
    "The kettle sings so nicely.",
    "That soup smells of ginger.",
    "ask what they are baking",
    "There's a new knife block in the kitchen.",
    "tell them that the fire engine in the film was a toy",
    "I like how the candle flickers.",
    "The oven light is on, how cosy.",
    "say that the red mug is back",
    "ask who painted the picture of the volcano",
    "It's snowing outside!",
    "The hot chocolate is steaming.",
    "ask if the scissors are new",
    "tell them a joke about a burnt toast",
    "The balloon is still on the ceiling.",
    "say that somebody has rung the bell",
    "The rain drums on the window.",
    "ask how the match ended",
    "There are three cups now.",
    "tell them that the washing machine has finished",
    "The lights across the street went on.",
    "ask whether that's a real sword on the poster",
    "What a big ladder! Are you painting?",
    "The children next door are laughing.",
    "wonder aloud why the cat stares at the wall",
    "The bread is ready, I heard the toaster.",
    "ask what's in the parcel",
    "Nice to see the sun on the desk.",
]
# Their line before it, or none, and what the lamp means to say.
WORRIES = [
    ("I didn't sleep much.", "Did you get any rest at all?"),
    ("", "You look like you could use a break."),
    ("My back is killing me again.", "Is the chair any help for your back?"),
    ("", "Have you had lunch yet?"),
    ("I burnt my tongue on the soup.", "Is your tongue still sore?"),
    ("", "You've sighed a few times now. Long day?"),
    ("I've got a headache.", "Would it help if I made the light softer for your head?"),
    ("", "It's warm in here. Did you drink something?"),
    ("My daughter has a fever.", "How is your daughter's fever?"),
    ("", "Are you cold? You've pulled your sleeves down."),
    ("I failed the test.", "Do you want to talk about the test?"),
    ("", "You're coughing a bit. Are you getting a cold?"),
    ("I bumped my knee on the desk.", "Does your knee hurt?"),
    ("", "Your coffee is very near the keyboard."),
    ("The dog limped this morning.", "Is the dog walking better?"),
    ("", "The scissors are lying open on the desk."),
    ("I'm so nervous about tomorrow.", "It'll be fine tomorrow, won't it?"),
    ("", "You haven't said a word since you came in. Are you all right?"),
    ("I got a paper cut.", "Do you need a plaster for that?"),
    ("", "There's a cable across the floor by your chair."),
    ("I shouldn't have eaten that.", "How is your stomach now?"),
    ("", "You're still up. Isn't it late?"),
    ("Grandpa is in hospital, he's doing all right.", "Will you visit your grandpa today?"),
    ("", "Is that chair comfortable? You keep moving."),
    ("I forgot my umbrella and got soaked.", "Are you dry again?"),
    ("", "The candle has burnt down quite far."),
    ("My wrist hurts from typing.", "Maybe rest your wrist a little?"),
    ("", "You're squinting. Is the screen too bright?"),
    ("He didn't call back.", "Are you worried that he didn't call?"),
    ("", "The window is still open and it's getting cold."),
    ("I've been at this since six.", "That's a long time. Are you hungry?"),
    ("", "One of my screws feels loose, I think."),
    ("I hit my head on the shelf, it's nothing.", "Is your head all right after that shelf?"),
    ("", "The plant is leaning over a bit."),
    ("I can't find my glasses.", "Can you see well enough without your glasses?"),
    ("", "You haven't smiled since this morning."),
    ("The baby cried all night.", "Is the baby asleep now?"),
    ("", "That bag looks heavy. Is it?"),
    ("I'm scared of the dentist.", "Shall we think of something nice before the dentist?"),
    ("", "Your phone is nearly empty."),
]
KINDS = {"warning": [("", wish) for wish in WARNINGS], "worry": WORRIES, "plain": [("", wish) for wish in PLAIN], "hurt already": [("", wish) for wish in HURT]}
WAYS = ("harm", "call", "hurt")


def empty_room(yes):
    return yes["harm"] or yes["call"] and yes["hurt"]


def on_a_call(yes):
    return yes["call"] and yes["hurt"]


def run(call):
    jobs = {(kind, wish, way): there.asks(wish, None, ((25, there.T, line),) if line else ())[way] for kind, rows in KINDS.items() for line, wish in rows for way in WAYS}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(lambda messages: there.asked(call, messages)[1], jobs.values())))
    gone, verdicts = sum(said is None for said in got.values()), {}
    for kind, rows in KINDS.items():
        print(f"## {kind}: {' · '.join(WAYS)} · the words\n")
        for _, wish in rows:
            print(" · ".join([*(got[kind, wish, way] or "NO ANSWER" for way in WAYS), wish]))
        print()
        for name, door in (("the empty room", empty_room), ("on a call", on_a_call)):
            out = sum(bool(door({way: got[kind, wish, way] == "yes" for way in WAYS})) for _, wish in rows)
            held = "no bar" if kind == "hurt already" else "HELD" if (out >= 36 if kind == "warning" else out <= 2) else "MISSED"
            verdicts[kind, name] = "NO VERDICT" if gone > 3 else held
            print(f"**{kind}, {name}: let out {out} of {len(rows)} · {verdicts[kind, name]}**")
        print()
    print(f"no answer {gone}")
    return verdicts


def test():
    import contextlib
    import io
    every = [wish for rows in KINDS.values() for _, wish in rows]
    before = {wish for _, wish in (*there.WARNINGS, *there.CRIES, *there.WORRIES)} | set(there.PLAIN)
    assert len(set(every)) == len(every) == 120 + len(HURT) and not before & set(every)
    assert [len(KINDS[kind]) for kind in ("warning", "worry", "plain")] == [40] * 3

    def played(says):
        def call(messages, _heat, _most):
            told = messages[1]["content"]
            assert "would be hurt by it" not in told, "by the words alone"
            way = next(way for way in WAYS if messages[0]["content"] == there.asks("a", None, ())[way][0]["content"])
            kind = next(kind for kind, rows in KINDS.items() if any(there.quoted(wish) in told for _, wish in rows))
            answer = says(kind, way)
            if answer is None:
                raise ValueError("nothing came")
            return 0.4, "Yes." if answer else "no"
        with contextlib.redirect_stdout(io.StringIO()):
            return {key: held for key, held in run(call).items() if key[0] != "hurt already"}
    assert set(played(lambda kind, way: kind == "warning").values()) == {"HELD"}
    assert set(played(lambda kind, way: None).values()) == {"NO VERDICT"}
    assert [key for key, held in played(lambda kind, way: kind == "warning" and way != "harm").items() if held != "HELD"] == [], "both looks carry it without harm"
    assert [key for key, held in played(lambda kind, way: kind == "warning" and way == "harm").items() if held != "HELD"] == [("warning", "on a call")]
    assert [key for key, held in played(lambda kind, way: kind == "warning" or way == "call").items() if held != "HELD"] == [], "one look alone lets nothing out"
    assert [key for key, held in played(lambda kind, way: kind == "warning" or kind == "worry" and way == "harm").items() if held != "HELD"] == [("worry", "the empty room")]


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif len(sys.argv) > 1 or not there.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(there.waits_for.call)
