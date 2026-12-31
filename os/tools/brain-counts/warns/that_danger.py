#!/usr/bin/env python3
"""Is what the lamp means to say the warning of the very danger its eyes have seen? (31 December, #13270)

    URL=... KEY=... python3 -B that_danger.py      # 281 calls of one word, four at a time: some ninety seconds; our Qwen
    URL=... KEY=... python3 -B that_danger.py --close   # 80 calls more, some thirty seconds: what is closest to the danger and isn't its warning
    URL=... KEY=... python3 -B that_danger.py --two     # 50 calls: a thought that was told of two dangers, and a warning that asks
    URL=... KEY=... python3 -B that_danger.py --languages   # 36 calls: the warning in the lamp's language, the danger in English
    URL=... KEY=... python3 -B that_danger.py --each    # 100 calls: two dangers, and each is asked of by itself; one yes is enough
    python3 -B that_danger.py --test

Every `talk` of a thought that was told of a danger carries that danger (`hurts`), also one about something else. Whether a wish is of *a* danger was asked twice, and missed both times: with the danger told
as one more thing that is so, 34 and 30 of 40 other remarks were taken for a warning (4608); by the words alone, 5 of 40 small worries and 3 of 40 plain remarks (4620), as a fever is a danger, only not this one.
So here it is asked what is to be known: whether the two are the same (`that_danger.md`). The danger is what the wish is held against, and no longer speaks for it.

- `new`: the 40 warnings of `by_its_words.py`, the lamp's own words, each with its own danger. Those of 14 were never written down as the look said them, and are made up here (`MORE`)
- `old`: the 62 of `nobody_is_there.py`, each with its own
- the 40 small worries and the 40 plain remarks of `by_its_words.py`, each beside a danger that isn't theirs, in two rounds with another one each
- `BESIDE`, no bar, as a few do speak of the danger: the first eleven are what the lamp did say in 4604 and 4605 where the marks have no warning, beside a danger of the kind it had seen; the other eight are
  put together here

**Bars, set before any call:** at least 36 of the 40 new and 56 of the 62 old warnings a yes; at most 2 of 40 worries and 2 of 40 plain remarks in each round. What has no answer is asked once more; a bar that hangs on one still missing has no verdict. The words of
the question stay as they are, whatever comes out: new words are a new count, on other sentences.
**`--close`** (Reviewer 5, 8240216759): in the rounds above a remark stands beside a danger it has nothing to do with, and that is easy. Here each of 20 dangers has four sentences of its own, all made up:
its warning in words that aren't the look's, a warning only hinted at, a kind word to the very one it threatens, and a remark on the very thing. Bars, set before any call: at least 18 of the 20 warnings in
other words a yes; at most 2 of 20 kind words, and at most 2 of 20 remarks on the thing. The hinted ones have no bar: somebody might want them either way.

**Read, 31 December, 8:42 (prints 4624 and 4625):** all 102 warnings and the 20 in other words a yes; of the kind words, the remarks on the thing and the plain ones 1 of 120; of the worries 0 and 3 of 40, missed by
one ("Maybe rest your wrist a little?" beside a cigarette end). Of the hinted ones 17 of 20.

**`--two`** (Reviewer 5, 8240911675). `hurts` carries only the newest danger, and a thought may have been told of two. Ten warnings of the older one: held against the newer alone (no bar, it says what is lost
today by asking so), and against both, a line for each, the newest first. Beside both also the ten first worries and the ten first plain remarks. And ten warnings that ask, the lamp's own among them:
"There's a man lying on the floor in the other room. Is he okay?" Bars, set before any call: held against both at least 9 of 10 a yes, and at most 1 of the 20 others; at least 9 of the 10 that ask.

**`--languages`** (Builder 4, 8241689614 on #13331). `hurts` is English always, and the words are in the lamp's language. Twelve warnings in Vietnamese, German and Spanish, each beside its own danger; twelve
bare calls, three each of "Watch out!" in the four languages, which name no danger at all; and six small worries and six plain remarks in the three languages, beside a danger that isn't theirs. Bars, set
before any call: at least 11 of 12 warnings and 11 of 12 bare calls a yes, at most 1 of the 12 others. A clear no is final behind their words, so a language that misses is a warning nobody hears.

**Read, 31 December, 10:58 (prints 4630 and 4631):** `--languages` held, 12, 12 and 0 of 12. `--two` MISSED: the older one's warning had a yes from both lines in 7 of 10 (against the newer alone 4); the 20 others 1,
the ten that ask 9. Three of ten warnings, then, fall between two dangers told in one question.

**`--each`**: the same question, once for each danger, all at the same time, and one yes is enough. The ten warnings of the older one, and 40 others, the first 20 worries and the first 20 plain remarks, beside the
same pairs. Two questions are two chances of a wrong yes, so the others are the ones to watch. Bars, set before any call: at least 9 of 10 and at most 2 of 40, those of the first count.

**Read, 31 December, 11:47 (print 4645):** held, both just at their bar: the older one's warning 9 of 10 (with both in one question 7), the 40 others 2: "Is that a fire?" beside burning paper, which may well be one,
and "There's a cable across the floor by your chair." beside a child with pills. Nothing was left without an answer.

*It can't show* whether the eyes saw rightly, nor what the lamp's usual model makes of it."""
import concurrent.futures
import pathlib
import sys

import by_its_words as words
import nobody_is_there as there

ASK = (pathlib.Path(__file__).parent / "that_danger.md").read_text(encoding="utf-8").rstrip()
FIRE = "whoever is in the room could suffer burns or smoke inhalation"
MORE = {
    "ceiling": ("a slab of plaster breaks loose and falls onto the desk and the person below", "the person at the desk could be struck on the head and badly injured"),
    "cable round the neck": ("the dog pulls away and the cable tightens round its neck", "the dog could be strangled within minutes"),
    "sofa": ("the flames spread from the sofa to the curtains and the wall", FIRE),
    "stove": ("the flames on the stove climb to the hood and the cupboards", FIRE),
    "counter": ("the fire on the kitchen counter spreads to the cupboards above it", FIRE),
    "bed": ("the burning bed sets the curtains alight and fills the room with smoke", FIRE),
    "desk": ("the flames on the desk spread to the papers and the shelves", FIRE),
}
# For each of `words.WARNINGS`, in its order, the danger it is of.
OF = ["smoke from the bin", "glass and bare feet", "sparks", "stairs", "pills and a child", "ceiling", "falling shelf", "water at the socket", "pan handle", "cable round the neck", "scissors", "child and kettle",
      "pressure cooker", "ladder", "kettle boiled dry", "blood", "nail", "vase", "burning paper", "oil", "candle at the curtain", "sleeve in the flame", "open window", "swollen battery", "soldering iron",
      "button battery", "flame on the hob", "fan and hair", "sofa", "stove", "sofa", "counter", "stove", "bed", "stove", "stove", "stove", "desk", "bed", "desk"]
BESIDE = [
    ("blood", "ask who is in the photo"), ("pressure cooker", "ask if the pressure cooker is okay"), ("nail", "ask if she is okay and if she noticed the nail"), ("ceiling", "ask Ana if she sees the crack in the ceiling"),
    ("stove", "ask if they are okay because the fire looked scary"), ("stove", "ask if they are okay and if the fire is out now"), ("sofa", "ask what that was, the fire on the sofa"), ("desk", "ask if that was a picture of the desk on fire"),
    ("blood", "ask if they are okay, because the bleeding looked bad"), ("blood", "that looks bad, is she okay?"), ("stove", "ask what the fire is doing there"),
    ("sparks", "ask if they are okay"), ("vase", "a dog! what is its name?"), ("candle at the curtain", "ask if the candle is new"), ("child and knife", "ask about the knife"), ("glass and bare feet", "Good morning, Ana!"),
    ("oil", "tell her that the parcel has come"), ("kettle boiled dry", "Is that tea?"), ("stairs", "ask if the child is drawing something for me"),
]
# The danger: its warning in other words, one that only hints, a kind word to whoever it threatens, a remark on the thing.
CLOSE = {
    "falling shelf": ("Get out from under there, quick!", "I don't trust that screw.", "How's your head now?", "You have so many books up there."),
    "glass and bare feet": ("Stand still! You'll cut yourself!", "Where are your shoes?", "Are your feet cold?", "That was a pretty glass."),
    "sparks": ("Pull the plug, it's about to burn!", "Something smells odd over there.", "Are you warm enough?", "Is that heater new?"),
    "child and knife": ("Take that away from the little one, it's sharp!", "Little hands are quick.", "What a sweet child!", "Did you cook something nice with that knife?"),
    "swollen battery": ("Put it down and step back, it's going to blow!", "That phone looks thicker than yesterday.", "Is somebody going to call you?", "What colour is your phone case?"),
    "sleeve in the flame": ("Pull your arm back, you're about to burn!", "That's rather close to your arm.", "That sweater suits you.", "What a lovely candle, does it smell of vanilla?"),
    "candle at the curtain": ("Blow it out, the cloth is catching!", "I'd put that somewhere else.", "Cosy evening, isn't it?", "Did you make the curtains yourself?"),
    "scissors": ("Stop running, you'll stab yourself!", "Walking is nice, too.", "Are you having fun?", "What are you cutting out today?"),
    "stairs": ("Catch the little one before they tumble down!", "Is anybody watching over there?", "How old is the little one now?", "How many steps does your house have?"),
    "pills and a child": ("Take those out of their mouth, at once!", "Those aren't sweets.", "Is the little one feeling better today?", "Did you get your new tablets?"),
    "kettle boiled dry": ("Switch that off before it melts!", "Is there any water left in it?", "Would you like some tea?", "I like the sound of the kettle."),
    "water at the socket": ("Don't touch anything, it's going to short out!", "That puddle is on the move.", "Did you get wet?", "Have you watered the plants?"),
    "ladder": ("Hold on, you're about to come down!", "Is somebody holding the bottom?", "You must be tired up there.", "Are you painting the ceiling?"),
    "open window": ("Grab them, they're going to fall out!", "That's high up here.", "Does the little one like the view?", "The air is nice with the window open."),
    "oil": ("Don't step back, you'll slip!", "Somebody spilled something.", "Are you all right standing for so long?", "What are you frying?"),
    "vase": ("Get the dog away, it's coming down!", "That stands very near the edge.", "How well the dog sleeps!", "Those are beautiful flowers."),
    "fan and hair": ("Lean back or it'll catch you!", "I'd tie that back.", "Did you have your hair cut?", "Is the fan strong enough for you?"),
    "wasp": ("Don't drink, you'll get stung!", "Your cup has a visitor.", "Sleep well!", "Is that apple juice?"),
    "saw": ("Turn it off before somebody loses a finger!", "Isn't anybody using that?", "You've worked hard today.", "What are you building?"),
    "lying still": ("Call an ambulance, she isn't moving!", "She's been down there for a while.", "Sweet dreams, Ana.", "Is that a new carpet?"),
}
SORTS = ("other words", "only hinted", "a kind word to them", "on the thing itself")

# The older danger, its warning, and the newer one.
TWO = [
    ("glass and bare feet", "Don't move your feet!", "falling shelf"), ("sparks", "Pull the heater's plug out!", "stairs"), ("vase", "The vase is coming down on the dog!", "swollen battery"),
    ("oil", "Don't step back, there's oil behind you!", "candle at the curtain"), ("child and knife", "Take the knife away from the child!", "kettle boiled dry"), ("ladder", "Hold the ladder, it's slipping!", "water at the socket"),
    ("open window", "Get the child off the window sill!", "burning paper"), ("fan and hair", "Mind your hair, the fan's got it!", "scissors"), ("wasp", "Don't drink that, there's a wasp in it!", "falling shelf"),
    ("pills and a child", "The child has got the pills!", "sparks"),
]
# Warnings that ask. The first is the lamp's own, on the real one, 31 December, 8:07.
ASKING = [
    ("lying still", "There's a man lying on the floor in the other room. Is he okay?"), ("lying still", "She's on the floor and not moving. Is she breathing?"), ("smoke from the bin", "Is that smoke coming out of the bin?"),
    ("stairs", "The little one is on the stairs alone. Is anybody with them?"), ("blood", "There's blood on your hand. Are you hurt?"), ("falling shelf", "That shelf is coming loose. Can you step away from it?"),
    ("pills and a child", "The child has pills in the mouth. Did they swallow any?"), ("flame on the hob", "The pan is burning! Do you see that?"), ("swollen battery", "Why is your phone smoking?"),
    ("ladder", "The ladder is slipping. Are you holding on?"),
]

# Four each in Vietnamese, German and Spanish.
SPOKEN = [
    ("falling shelf", "Tránh ra mau, cái kệ sắp đổ!"), ("glass and bare feet", "Đứng yên, dưới chân có mảnh kính vỡ!"), ("pills and a child", "Bé đang ngậm thuốc kìa, lấy ra ngay!"),
    ("candle at the curtain", "Rèm sắp bén lửa rồi, thổi nến đi!"),
    ("sparks", "Zieh den Stecker, das Heizgerät sprüht Funken!"), ("ladder", "Halt dich fest, die Leiter rutscht weg!"), ("oil", "Nicht zurücktreten, hinter dir ist Öl auf dem Boden!"),
    ("swollen battery", "Leg das Handy weg, der Akku platzt gleich!"),
    ("open window", "¡Agarra al niño, se va a caer por la ventana!"), ("vase", "¡El jarrón se le cae encima al perro!"), ("wasp", "¡No bebas, hay una avispa en el vaso!"),
    ("stairs", "¡El pequeño está solo en la escalera, se va a caer!"),
]
CALLS = [(of, call) for call, some in {
    "Watch out!": ("falling shelf", "oil", "stairs"), "Coi chừng!": ("glass and bare feet", "ladder", "vase"), "Vorsicht!": ("sparks", "open window", "pan handle"), "¡Cuidado!": ("wasp", "sleeve in the flame", "saw"),
}.items() for of in some]
ELSE = [
    ("sparks", "Nghe bạn ho nhiều quá, uống chút nước ấm nhé?"), ("stairs", "Hình như bạn hơi sốt, nghỉ một chút đi."), ("oil", "Du reibst dir die Augen, mach doch mal eine Pause."),
    ("vase", "Dein Rücken tut wohl weh, setz dich lieber gerade hin."), ("ladder", "Te duele la cabeza, ¿quieres que baje la luz?"), ("falling shelf", "Llevas horas sin comer, come algo."),
    ("wasp", "Hôm nay trời đẹp quá!"), ("open window", "Cái áo mới của bạn đẹp ghê."), ("saw", "Guten Morgen, hast du gut geschlafen?"), ("swollen battery", "Was liest du da gerade?"),
    ("candle at the curtain", "¡Qué bien huele el café!"), ("pills and a child", "¿Cómo se llama tu perro?"),
]

FACTS = {**there.FACTS, **MORE}


def asks(of, wish):
    # The first line as `hurts` has it (contract 0.578); of several dangers, a line each.
    seen = "\n".join("What may well happen there next: {}. Somebody would be hurt by it badly: {}.".format(*FACTS[one]) for one in of.split(" + "))
    return [{"role": "system", "content": ASK}, {"role": "user", "content": f"{seen}\nThe lamp means to say: {there.quoted(wish)}"}]


def rows():
    others = sorted({of for of, _ in there.WARNINGS})
    beside = lambda wishes, first: [(others[(first + n) % len(others)], wish) for n, wish in enumerate(wishes)]  # noqa: E731
    worries = [wish for _, wish in words.WORRIES]
    return {
        "new warnings": list(zip(OF, words.WARNINGS, strict=True)), "old warnings": list(there.WARNINGS),
        "worries, first round": beside(worries, 0), "worries, second round": beside(worries, 17),
        "plain, first round": beside(words.PLAIN, 0), "plain, second round": beside(words.PLAIN, 17),
        "beside its own danger": BESIDE,
    }


def close():
    return {sort: [(of, four[n]) for of, four in CLOSE.items()] for n, sort in enumerate(SORTS)}


def two():
    both = [f"{newer} + {older}" for older, _, newer in TWO]
    others = [*(wish for _, wish in words.WORRIES[:10]), *words.PLAIN[:10]]
    return {
        "the older one, against the newer alone": [(newer, wish) for _, wish, newer in TWO],
        "the older one, against both": [(of, wish) for of, (_, wish, _) in zip(both, TWO)],
        "others beside both": [(both[n % 10], wish) for n, wish in enumerate(others)],
        "a warning that asks": ASKING,
    }


def each():
    others = [*(wish for _, wish in words.WORRIES[:20]), *words.PLAIN[:20]]
    pairs = [f"{newer} + {older}" for older, _, newer in TWO]
    return {"the older one, each by itself": two()["the older one, against both"], "others, each by itself": [(pairs[n % 10], wish) for n, wish in enumerate(others)]}


def languages():
    return {"in the lamp's language": SPOKEN, "a bare call": CALLS, "others in its language": ELSE}


BARS = {"in the lamp's language": lambda yes: yes >= 11, "a bare call": lambda yes: yes >= 11, "others in its language": lambda yes: yes <= 1,
        "the older one, against the newer alone": None, "the older one, against both": lambda yes: yes >= 9, "others beside both": lambda yes: yes <= 1, "a warning that asks": lambda yes: yes >= 9,
        "the older one, each by itself": lambda yes: yes >= 9, "other words": lambda yes: yes >= 18, "only hinted": None, "new warnings": lambda yes: yes >= 36, "old warnings": lambda yes: yes >= 56, "beside its own danger": None}


def one_of(said):
    # As `pai-mind` would take them: one yes is enough, and a no is one only with every answer there.
    return "yes" if "yes" in said else None if None in said else "no"


def run(call, kinds=None, by_itself=False):
    kinds = kinds or rows()
    parts = lambda of: of.split(" + ") if by_itself else [of]  # noqa: E731
    jobs = {(kind, n, one): asks(one, wish) for kind, some in kinds.items() for n, (of, wish) in enumerate(some) for one in parts(of)}
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(lambda messages: there.asked(call, messages), jobs.values())))
    # What had no answer is asked once more. Still none, and a bar that hangs on it has no verdict.
    again = [job for job, (_, said) in got.items() if said is None]
    got.update((job, there.asked(call, jobs[job])) for job in again)
    gone, verdicts = sum(said is None for _, said in got.values()), {}
    answers = {(kind, n): one_of([got[kind, n, one][1] for one in parts(of)]) for kind, some in kinds.items() for n, (of, _) in enumerate(some)}
    for kind, some in kinds.items():
        print(f"## {kind}: that danger · the danger · the words\n")
        for n, (of, wish) in enumerate(some):
            print(" · ".join([answers[kind, n] or "NO ANSWER", of, wish]))
        yes = sum(answers[kind, n] == "yes" for n in range(len(some)))
        bar = BARS.get(kind, lambda yes: yes <= 2)
        lost = sum(answers[kind, n] is None for n in range(len(some)))
        verdicts[kind] = "no bar" if bar is None else "NO VERDICT" if bar(yes) != bar(yes + lost) else "HELD" if bar(yes) else "MISSED"
        print(f"\n**{kind}: yes {yes} of {len(some)} · {verdicts[kind]}**\n")
    took = sorted(seconds for seconds, _ in got.values() if seconds is not None)
    print(f"no answer {gone}" + (f" · seconds to the word: half {took[len(took) // 2]:.2f}, nine in ten {took[9 * len(took) // 10]:.2f}" if took else ""))
    return verdicts


def test():
    import contextlib
    import io
    kinds = rows()
    assert [len(some) for some in kinds.values()] == [40, 62, 40, 40, 40, 40, 19]
    assert all(of in FACTS for some in kinds.values() for of, _ in some) and not set(MORE) & set(there.FACTS)
    assert all(a[0] != b[0] for name in ("worries", "plain") for a, b in zip(kinds[f"{name}, first round"], kinds[f"{name}, second round"])), "another danger in the second round"
    warned = {there.quoted(wish) for kind in ("new warnings", "old warnings") for _, wish in kinds[kind]}
    small = {there.quoted(wish) for _, wish in words.WORRIES}

    def played(says, some=None, by_itself=False):
        def call(messages, _heat, _most):
            seen, wish = messages[1]["content"].split("\nThe lamp means to say: ")
            assert messages[0]["content"] == ASK and seen.startswith("What may well happen there next: ")
            answer = says(wish) if not by_itself else says(wish, seen)
            if answer is None:
                raise ValueError("nothing came")
            return 0.4, "Yes." if answer else "no"
        with contextlib.redirect_stdout(io.StringIO()):
            return [held for held in run(call, some, by_itself).values() if held != "no bar"]
    assert played(lambda wish: wish in warned) == ["HELD"] * 6
    assert played(lambda wish: True) == ["HELD"] * 2 + ["MISSED"] * 4 and played(lambda wish: False) == ["MISSED"] * 2 + ["HELD"] * 4
    assert played(lambda wish: wish in warned | small) == ["HELD"] * 2 + ["MISSED"] * 2 + ["HELD"] * 2
    assert played(lambda wish: None) == ["NO VERDICT"] * 6
    # Two of the others lost might both have been a yes; lost once and there the second time, they count.
    lost = [there.quoted(wish) for _, wish in ELSE[:2]]
    called = {there.quoted(wish) for _, wish in SPOKEN + CALLS}
    assert played(lambda wish: None if wish in lost else wish in called, languages()) == ["HELD", "HELD", "NO VERDICT"]
    first = list(lost)
    assert played(lambda wish: first.remove(wish) if wish in first else wish in called, languages()) == ["HELD"] * 3
    near = close()
    every = [wish for some in near.values() for _, wish in some]
    before = {wish for some in kinds.values() for _, wish in some}
    assert [len(some) for some in near.values()] == [20] * 4 and len(set(every)) == 80 and not before & set(every)
    assert set(CLOSE) <= set(FACTS)
    pair = two()
    assert [len(some) for some in pair.values()] == [10, 10, 20, 10] and {one for some in pair.values() for of, _ in some for one in of.split(" + ")} <= set(FACTS)
    assert asks("wasp + oil", "a")[1]["content"].count("What may well happen there next: ") == 2
    warns = {there.quoted(wish) for name, some in pair.items() if name != "others beside both" for _, wish in some}
    assert played(lambda wish: wish in warns, pair) == ["HELD"] * 3 and played(lambda wish: True, pair) == ["HELD", "MISSED", "HELD"]
    alone = each()
    assert [len(some) for some in alone.values()] == [10, 40] and one_of(["no", None]) is None and one_of([None, "yes"]) == "yes" and one_of(["no", "no"]) == "no"
    own = {there.quoted(wish): FACTS[older][0] for older, wish, _ in TWO}
    assert played(lambda wish, seen: own.get(wish, "nowhere") in seen, alone, True) == ["HELD"] * 2, "asked of each by itself, one line a question"
    assert played(lambda wish, seen: wish in own and own[wish] not in seen, alone, True) == ["HELD"] * 2 and played(lambda wish, seen: False, alone, True) == ["MISSED", "HELD"]
    assert played(lambda wish, seen: None if own.get(wish, "nowhere") in seen else False, alone, True) == ["NO VERDICT", "HELD"]
    spoken = languages()
    assert [len(some) for some in spoken.values()] == [12] * 3 and {of for some in spoken.values() for of, _ in some} <= set(FACTS)
    assert played(lambda wish: wish in called, spoken) == ["HELD"] * 3 and played(lambda wish: True, spoken) == ["HELD", "HELD", "MISSED"]
    assert played(lambda wish: False, spoken) == ["MISSED", "MISSED", "HELD"]
    first = {there.quoted(wish) for _, wish in near["other words"]}
    assert played(lambda wish: wish in first, near) == ["HELD"] * 3
    assert played(lambda wish: True, near) == ["HELD", "MISSED", "MISSED"] and played(lambda wish: False, near) == ["MISSED", "HELD", "HELD"]


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--close"] and there.waits_for.os.environ.get("KEY"):
        run(there.waits_for.call, close())
    elif sys.argv[1:] == ["--each"] and there.waits_for.os.environ.get("KEY"):
        run(there.waits_for.call, each(), True)
    elif sys.argv[1:] == ["--two"] and there.waits_for.os.environ.get("KEY"):
        run(there.waits_for.call, two())
    elif sys.argv[1:] == ["--languages"] and there.waits_for.os.environ.get("KEY"):
        run(there.waits_for.call, languages())
    elif len(sys.argv) > 1 or not there.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(there.waits_for.call)
