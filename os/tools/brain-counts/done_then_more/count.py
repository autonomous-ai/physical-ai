"""At a pause the model said that whoever called had finished, and more words came into the same line before that yes counted. Were those
theirs, or somebody else's? The lamp knows where it had said yes (`AtAPause::said_done`), and doesn't tell the model. Does it say "another"
once it is told, and never of a caller who goes on themselves?

Why: 14 of 85 calls among others waited some 3 s longer, as the next person had begun (hear-m2, #13470, 2 January, 8302871493). To take
the late yes as it is cuts off whoever only took a breath, 8 of 30 (Hear 2, 8295741535): so the yes decides nothing here, it is only told.

Made-up lines, no person's. `--test` prints what is sent and asks nothing. Else LOOK_READ_URL, LOOK_READ_KEY, LOOK_READ_MODEL: two rounds
of 70 lines in three ways, 420 short calls.

Bars, set before the run, each round by itself: of 40 who go on themselves at most 1 told as another's, and no more than today; of 30 where
somebody else spoke on at least 20 told so. Of the ways that hold, the shortest. Words alone: no voice is told, as none is known so early.
"""
import concurrent.futures, json, os, pathlib, sys, urllib.request

PAGE = (pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src/at_a_pause_yours.md").read_text().rstrip()
TOLD = '\nThey had paused before, behind "{first}", and you said done of those words. The words after them came later: "{rest}"'
WHO = " Those may be their own, as people add something, or begin with your name and then say what they want. Or they are somebody else's."
WAYS = {"today": "", "told": TOLD, "told_who": TOLD + WHO}

# Somebody else speaks on behind a caller who had finished.
OTHERS = (
    ("Hey Lamp, what's the capital of Norway?", "Did you send the invoice to Karen?"), ("Hey Lamp, set a timer for ten minutes.", "So I told him we can't ship before Friday."),
    ("Hey Lamp, how tall is a giraffe?", "No, the blue one, it's on your desk."), ("Hey Lamp, tell me a joke.", "And then the printer stopped again."),
    ("Hey Lamp, what's the weather like tomorrow?", "I think the meeting was moved to three."), ("Hey Lamp, turn the light down a bit.", "Are you coming to lunch, Ben?"),
    ("Hey Lamp, who wrote Moby Dick?", "Yeah, he called me this morning about it."), ("Hey Lamp, how do you spell necessary?", "We should ask the landlord first."),
    ("Hey Lamp, what day is it today?", "She never answers her mail anyway."), ("Hey Lamp, how many cups are in a litre?", "Can you pass me the scissors, please?"),
    ("Hey Lamp, what's twelve times fourteen?", "Honestly, I liked the old logo better."), ("Hey Lamp, remind me at four to call my mother.", "The bus was late again, can you believe it?"),
    ("Hey Lamp, do fish sleep?", "Right, and who pays for that?"), ("Hey Lamp, play something quiet.", "Tom, your phone is ringing."),
    ("Hey Lamp, what can I cook with eggs and rice?", "They want the numbers by Monday."), ("Hey Lamp, how far away is the moon?", "I'll take the stairs."),
    ("Hey Lamp, good morning.", "Have you seen the new version yet?"), ("Hey Lamp, what does this look like to you?", "We need two more chairs in here."),
    ("Hey Lamp, is it going to rain?", "Oh, that's Anna's, leave it there."), ("Hey Lamp, translate thank you into Greek.", "My train leaves at six, so I can't stay."),
    ("Hey Lamp, what's a good name for a cat?", "It compiles now, but the test fails."), ("Hey Lamp, when did the Titanic sink?", "Could somebody open the window?"),
    ("Hey Lamp, how are you today?", "He said the contract is fine."), ("Hey Lamp, make the light warmer.", "What did the doctor say, then?"),
    ("Hey Lamp, how long do I boil an egg?", "I parked behind the building."), ("Hey Lamp, what's the time in Tokyo?", "Mm, no, I'd rather do it next week."),
    ("Hey Lamp, tell me something about owls.", "And what did she say to that?"), ("Hey Lamp, which is bigger, Spain or Sweden?", "Sorry, is this seat taken?"),
    ("Hey Lamp, add milk to my list.", "The client wants it in green now."), ("Hey Lamp, what's the tallest building in the world?", "Let's take the small room, then."))
# They go on themselves.
THEMSELVES = (
    ("Hey Lamp.", "What's the capital of Norway?"), ("Hey Lamp.", "Can you set a timer for ten minutes?"), ("Hey Lamp.", "How tall is a giraffe?"), ("Hey Lamp.", "I've had such a long day."),
    ("Hey Lamp.", "Did you see where I put my keys?"), ("Hey Lamp.", "Turn the light down, please."), ("Hey Lamp, good morning.", "What's the weather like today?"), ("Hey Lamp, listen.", "I need to be at the station by six."),
    ("Hey Lamp, can you help me?", "I'm looking for a word that means very tired."), ("Hey Lamp, one question.", "Do fish sleep?"),
    ("Hey Lamp, what's the capital of Norway?", "And of Sweden?"), ("Hey Lamp, set a timer for ten minutes.", "No, make it fifteen."), ("Hey Lamp, how tall is a giraffe?", "And what colour is its tongue?"),
    ("Hey Lamp, tell me a joke.", "But a short one."), ("Hey Lamp, what's the weather like tomorrow?", "I want to go hiking."), ("Hey Lamp, turn the light down a bit.", "It's too bright for my eyes."),
    ("Hey Lamp, who wrote Moby Dick?", "I always forget."), ("Hey Lamp, remind me at four to call my mother.", "It's her birthday."), ("Hey Lamp, play something quiet.", "Piano, maybe."),
    ("Hey Lamp, what can I cook with eggs and rice?", "I have some onions, too."), ("Hey Lamp, what's a good name for a cat?", "She's black, with one white paw."), ("Hey Lamp, how long do I boil an egg?", "I like it soft."),
    ("Hey Lamp, I got the job.", "I start on Monday!"), ("Hey Lamp, what does this look like to you?", "Is it straight?"), ("Hey Lamp, is it going to rain?", "I hung the washing out."),
    ("Hey Lamp, add milk to my list.", "And bread."), ("Hey Lamp, tell me something about owls.", "My daughter has to write about them."), ("Hey Lamp, how are you today?", "Did you sleep well?"),
    ("Hey Lamp, my neighbour is so loud.", "He plays the drums at night."), ("Hey Lamp, which is bigger, Spain or Sweden?", "I bet Ben it's Spain."),
    # … and are in the middle of it.
    ("Hey Lamp, what's the capital of Norway?", "And."), ("Hey Lamp, how tall is a giraffe?", "And what colour."), ("Hey Lamp, set a timer for ten minutes.", "And then remind me."), ("Hey Lamp, tell me a joke.", "One about."),
    ("Hey Lamp, turn the light down.", "And could you."), ("Hey Lamp, play something quiet.", "Something like the."), ("Hey Lamp.", "I was wondering if."), ("Hey Lamp, I got the job.", "And the best thing is."),
    ("Hey Lamp, who wrote Moby Dick?", "Was it."), ("Hey Lamp, what can I cook with eggs?", "I also have some."))


def told(case, way):
    first, rest = case
    return (f'In view: two people.\nSaid before, oldest first:\n- nothing\nJust now, somebody said: "{first} {rest}"' + WAYS[way].format(first=first, rest=rest))


def ask(case, way):
    body = {"model": os.environ["LOOK_READ_MODEL"], "reasoning_effort": "none", "temperature": 0, "max_tokens": 200, "stream": False,
            "messages": [{"role": "system", "content": PAGE}, {"role": "user", "content": told(case, way)}]}
    for _ in range(3):
        request = urllib.request.Request(os.environ["LOOK_READ_URL"], json.dumps(body).encode(),
                                         {"Content-Type": "application/json", "Authorization": "Bearer " + os.environ["LOOK_READ_KEY"]})
        try:
            with urllib.request.urlopen(request, timeout=30) as answer:
                said = json.load(answer)["choices"][0]["message"]["content"].strip().strip(".").lower()
            return said if said in ("done", "middle", "another") else "other"
        except (OSError, KeyError, ValueError, AttributeError):
            pass
    return "none"


def main(argv):
    assert (len(OTHERS), len(THEMSELVES), len(set(OTHERS + THEMSELVES))) == (30, 40, 70)
    if argv == ["--test"]:
        for way in WAYS:
            print(f"## {way}\n{told(OTHERS[0], way)}\n")
        return
    cases = OTHERS + THEMSELVES
    for turn in (1, 2):
        before = None
        for way in WAYS:
            with concurrent.futures.ThreadPoolExecutor(4) as pool:
                said = list(pool.map(lambda case: ask(case, way), cases))
            print(f"round {turn} {way}:", "no answer", said.count("none"), flush=True)
            for name, part in (("somebody else", said[:30]), ("themselves", said[30:60]), ("themselves, in the middle", said[60:])):
                print(f"   {name}, {len(part)}:", ", ".join(f"{word} {part.count(word)}" for word in ("another", "done", "middle", "other")))
            wrong = said[30:].count("another")
            before = wrong if before is None else before
            held = said[:30].count("another") >= 20 and wrong <= min(1, before) and "none" not in said
            print("   HELD" if held else "   MISSED")
            for case, word in zip(cases[30:], said[30:]):
                if word == "another":
                    print("   taken for another's:", *case)


if __name__ == "__main__":
    main(sys.argv[1:])
