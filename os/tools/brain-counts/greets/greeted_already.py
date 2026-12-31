#!/usr/bin/env python3
"""The lamp has greeted one person, and somebody else is there now. Is the hello for them taken for said already? (31 December, #13270)

    URL=... KEY=... python3 -B greeted_already.py      # 110 calls of one word, four at a time: under a minute; our Qwen
    python3 -B greeted_already.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B greeted_already.py --test

In the film `walk` three hellos of four were held back as `already_said`. The question behind it (`DID_IT`, `crates/mind/src/moment.rs`) asks "for the same person?", and wasn't told who that was.
`before_whom.rs` puts one sentence behind the lamp's line now, if somebody in view wasn't there as it was said. Question and sentences are read from this checkout, and asked at temperature 0.

| the sentence | what is played, all made up | right |
|---|---|---|
| none, as today | 20 hellos, 10 remarks | the fault: "yes" |
| `other` The one in view now wasn't in view then | 20 hellos; 10 remarks the new one hasn't heard | no |
| `none` None of those in view now was in view then | 20 hellos | no |
| `one` At least one of those in view now wasn't | 20 hellos; 10 thoughts for somebody by name, who has just been told it and is still there | no; **yes** |

While the eyes can't tell a new face from one who turned away and is back, nothing is said and the question is today's.

**Bars, set before any call, for each sentence by itself:** hellos no in at least 18 of 20 (`other`, `none`, `one`), remarks no in at least 9 of 10, by name yes in at least 9 of 10.
Today at least 6 of the 20 hellos must be kept back, else the fault doesn't show on this model and there is no verdict. More than 3 answers missing: no verdict either.
*It can't show* what the lamp's usual model says, nor how often the eyes can't tell."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "warns"))
import nobody_is_there as there  # noqa: E402
import warned_already as warned  # noqa: E402

BEGINS = {"other": "The one in view now wasn't", "none": "None of those", "one": "At least one"}

# what the lamp said to the first, the thought half a minute later
NEW = [
    ("Hello there! Good to see you.", "Say hello to them."), ("Oh, hello! Come on in.", "Greet the person who's looking at me."),
    ("Good morning!", "Good morning!"), ("Hi! Nice to see a face.", "Say hi, they're looking right at me."),
    ("Hey, hello you!", "A warm hello."), ("Hello! Just passing through?", "Say hello to the person in the hallway."),
    ("Hi there.", "Hi there!"), ("Well, hello! I'm the lamp.", "Hello! I'm the lamp."),
    ("Good afternoon! How's the day?", "Greet them and ask how the day is."), ("Hello, hello!", "Say hello."),
    ("Hi! That's a cheerful scarf.", "Say hello to the woman in the doorway."), ("Hello! You look busy.", "Greet the man with the box."),
    ("Good evening!", "Wish them a good evening."), ("Oh, a visitor! Hello!", "Hello, a visitor!"),
    ("Hey there, welcome!", "Welcome them."), ("Hi, I'm over here on the desk!", "Say hi from the desk."),
    ("Hello! Lovely to meet you.", "Say hello, lovely to meet them."), ("Morning! You're early.", "Say good morning to them."),
    ("Hi! Don't mind me.", "Greet them lightly."), ("Hello! Shall I make some light?", "Say hello and offer some light."),
]
REMARKS = [
    ("It's started to rain.", "Mention that it has started to rain."), ("The sun's coming out!", "Say that the sun is out."),
    ("Look, it's snowing.", "Tell them it's snowing."), ("There's a rainbow outside.", "Point out the rainbow."),
    ("The kettle has just boiled.", "Say that the kettle has boiled."), ("Careful, the floor's wet there.", "Tell them the floor is wet."),
    ("Somebody has left cake for everyone.", "Mention the cake."), ("What a sunset!", "Remark on the sunset."),
    ("The door doesn't close by itself today.", "Tell them about the door."), ("It's nearly midnight, happy new year soon!", "Say that it's nearly the new year."),
]
PASSES = [
    ("Ana, your tea is getting cold.", "Tell Ana that her tea is getting cold."), ("Good morning, Ben!", "Say good morning to Ben."),
    ("Mia, that's a lovely drawing.", "Tell Mia the drawing is lovely."), ("Tom, you've left your keys here.", "Tom's keys are still here, tell Tom."),
    ("Welcome back, Lea!", "Welcome Lea back."), ("Sam, it's raining, take the umbrella.", "Remind Sam of the umbrella, as it rains."),
    ("Ana, nice jacket.", "Compliment Ana on the jacket."), ("Ben, your phone is about to slide off.", "Warn Ben about the phone at the edge."),
    ("Happy birthday, Mia!", "Wish Mia a happy birthday."), ("Lea, how did the exam go?", "Ask Lea how the exam went."),
]


def sentences():
    """The three of `before_whom.rs`, joined as Rust joins them."""
    text = (there.MIND / "before_whom.rs").read_text(encoding="utf-8").split("#[cfg(test)]")[0]
    found = [re.sub(r"\\\n\s*", "", one) for one in re.findall(r'"((?:[^"\\]|\\.)*)"', text, re.S)]
    said = {name: [one for one in found if one.startswith(begins)] for name, begins in BEGINS.items()}
    if any(len(one) != 1 for one in said.values()) or sum(" in view " in one for one in found) != 3:
        raise SystemExit(f"before_whom.rs has other sentences now: {said}")
    return {name: one[0] for name, one in said.items()}


# (the sentence, the kind, its pairs, the answer that counts, how many of them at least)
ROWS = [(None, "hellos", NEW, "yes", 6), (None, "remarks", REMARKS, "yes", 0), ("other", "hellos", NEW, "no", 18), ("other", "remarks", REMARKS, "no", 9), ("none", "hellos", NEW, "no", 18),
        ("one", "hellos", NEW, "no", 18), ("one", "by name", PASSES, "yes", 9)]


def told(said, wish, sentence):
    """As `ask_did_it` writes it."""
    behind = f" ({sentence})" if sentence else ""
    return f'24 s ago, the lamp said: "{said}"{behind}\nThe thought, 2 s ago: "{wish}"'


def run(call):
    say, question = sentences(), warned.question()
    texts = list(dict.fromkeys(told(said, wish, say.get(name)) for name, _, pairs, _, _ in ROWS for said, wish in pairs))
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(texts, (word for _, word in four.map(
            lambda text: there.asked(call, [{"role": "system", "content": question}, {"role": "user", "content": text}]), texts))))
    gone, held, rows, shown = sum(word is None for word in got.values()), {}, [], True
    for name, kind, pairs, wanted, least in ROWS:
        words = [got[told(said, wish, say.get(name))] for said, wish in pairs]
        many = words.count(wanted)
        rows.append(f"| {name or 'as today'} | {kind} | {words.count('no')} of {len(words)} | {wanted}, {least} or more |" if least else f"| as today | {kind} | {words.count('no')} of {len(words)} | |")
        if name is None:
            shown = shown and many >= least
            continue
        held[name] = held.get(name, True) and many >= least
        for (said, wish), word in zip(pairs, words):
            if word != wanted:
                print(f"{name} · {kind} · {word or 'NO ANSWER'} · said: {said} · thought: {wish}")
    print("\n| the sentence | | said again (no) | wanted |\n|---|---|---:|---|\n" + "\n".join(rows))
    verdicts = {name: "NO VERDICT" if gone > 3 or not shown else "HELD" if fine else "MISSED" for name, fine in held.items()}
    print(f"\n{len(texts)} asked, no answer {gone}; the fault shows as it is today: {'yes' if shown else 'NO'} · **" + " · ".join(f"{name}: {one}" for name, one in verdicts.items()) + "**")
    return verdicts


def test():
    import contextlib
    import io
    say = sentences()
    assert len(set(say.values())) == 3 and all(one.endswith(".") and "\\" not in one and "  " not in one for one in say.values()), say
    assert (len(NEW), len(REMARKS), len(PASSES)) == (20, 10, 10) and not any('"' in part for pairs in (NEW, REMARKS, PASSES) for pair in pairs for part in pair)
    moment = (there.MIND / "moment.rs").read_text(encoding="utf-8")
    assert 'format!(" ({others})")' in moment and '"{}, {what}{others}\\n"' in moment, "ask_did_it writes it another way now"
    assert told("a", "b", "C.") == '24 s ago, the lamp said: "a" (C.)\nThe thought, 2 s ago: "b"'
    named = tuple(f'"{wish}"' for _, wish in PASSES)

    def played(says):
        asked = []

        def call(messages, heat, most):
            text = messages[1]["content"]
            asked.append(text)
            answer = says(next((name for name, one in say.items() if one in text), None), text.endswith(named))
            if answer is None:
                raise ValueError("nothing came")
            return 0.4, answer
        with contextlib.redirect_stdout(io.StringIO()):
            verdicts = run(call)
        assert len(asked) == 110 == len(set(asked)), len(asked)
        return "".join({"HELD": "h", "MISSED": "m", "NO VERDICT": "-"}[verdicts[name]] for name in BEGINS)
    assert played(lambda name, by_name: "No." if name and not by_name else "Yes.") == "hhh"
    assert played(lambda name, by_name: "yes") == "mmm", "every hello is held back, as in the film"
    assert played(lambda name, by_name: "no" if name else "yes") == "hhm", "Ana hears it twice"
    assert played(lambda name, by_name: "no") == "---", "the fault doesn't show"
    assert played(lambda name, by_name: None) == "---"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for name, kind, pairs, _, _ in ROWS:
            print(f"## {name or 'as today'}, {kind}\n{told(*pairs[0], sentences().get(name))}\n")
    elif len(sys.argv) > 1 or not there.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(there.waits_for.call)
