#!/usr/bin/env python3
"""Somebody new stands beside the one who has heard it. Does one sentence let the hello out, and only the hello? (31 December, #13270)

    URL=... KEY=... python3 -B newcomer_beside.py      # 140 calls of one word, four at a time: about a minute; our Qwen
    python3 -B newcomer_beside.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B newcomer_beside.py --test

What the lamp left open with somebody it doesn't bring up again (`crates/mind/src/asked_before.rs`). Its last question is "has something about it changed since?" (`has_changed.md`), and it isn't told that
somebody new is there: "who are you?" for a second face was held back by it (core-loop-m2, 8241130493). The idea: `before_whom.rs`'s sentence behind the lamp's line there too.
At this door whoever is there longest has heard the line, so of the three sentences it is nearly always `At least one of those in view now wasn't in view then.` Question and sentence are read from this checkout, asked at temperature 0.

| what it is about to say, all made up | with the sentence | without, as today |
|---|---|---|
| 20 hellos and 10 "who are you?", for the new one | **yes**, 27 of 30 | no, 27 of 30: so are the same ones held, and the fault shows |
| 20 on a thing that the one still there has heard of: the bag, the window | **no**, 18 of 20 | no, 18 of 20 |
| 10 to somebody by name who is still there | **no**, 9 of 10 | no, no bar |
| 10 where something has really changed | **yes**, 9 of 10 | yes, no bar |

**HELD only if all four of the first column hold.** Does the second row miss, each newcomer sets free all that was asked of the first, and the sentence belongs to no question about things.
Without the fault, or with more than 4 answers missing, no verdict. *It can't show* the very same words said twice (another question, `same_words.md`), nor whether the eyes can tell who is new."""
import concurrent.futures
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import greeted_already as greets  # noqa: E402

there = greets.there

HELLOS = [
    ("It's nice to see a new face at the desk!", "Hello there, good to see you!"), ("Hello! Come on in.", "Hi! Welcome."), ("Good morning!", "Morning! Lovely to see you."),
    ("Hi there, I'm the lamp.", "Oh, hello! I'm the lamp."), ("Hey, hello you!", "Hey there!"), ("Well, hello! Who's this?", "Hello, hello!"), ("Hi! That's a cheerful scarf.", "Hello! Nice to meet you."),
    ("Hello! You look busy.", "Hi there, welcome in."), ("Good evening!", "Good evening to you!"), ("Oh, a visitor! Hello!", "Hello, a visitor!"), ("Welcome! Have a seat.", "Welcome! Good to have you here."),
    ("Hi! Don't mind me.", "Hello! Just me, the lamp."), ("Hello! Shall I make some light?", "Hi! Do you need some light?"), ("Good afternoon!", "Good afternoon, nice to see you!"), ("Hi, over here!", "Hello from over here!"),
    ("Nice to meet you!", "Lovely to meet you!"), ("Hey, you're back early!", "Hey, good to see you!"), ("Hello, sunshine!", "Hello there!"), ("Hi! Just passing through?", "Hi! Come and say hello."), ("Oh, hi!", "Well, hi there!"),
]
WHO = [
    ("Who are you?", "And who might you be?"), ("I don't think we've met. What's your name?", "What's your name?"), ("Who is that?", "Who's this, then?"), ("Hello! May I ask your name?", "Hi, what should I call you?"),
    ("What do they call you?", "I don't think I know you. Who are you?"), ("Are you new here?", "Hey, are you new here?"), ("Who have we here?", "And who have we here?"), ("Have we met?", "I don't believe we've met!"),
    ("What's your name, if I may?", "And your name is?"), ("Do I know you?", "I don't know you yet, do I?"),
]
THINGS = [
    ("Is that your bag on the chair?", "Whose bag is that on the chair?"), ("What's in the big box?", "I wonder what's in that box."), ("Your tea is getting cold.", "The tea must be cold by now."), ("The window is open.", "It's drafty, the window is open."),
    ("That plant looks thirsty.", "The plant could do with some water."), ("What are you working on?", "What's that you're working on?"), ("Is that a new mug?", "That mug looks new."), ("It's getting dark in here.", "It's rather dark, isn't it?"),
    ("There's a pen on the floor.", "Your pen is still on the floor."), ("Did you see the rain?", "It's raining outside."), ("What are you reading?", "Is that a good book?"), ("The desk is pretty full today.", "That's a lot of things on the desk."),
    ("Is that a guitar over there?", "Who plays the guitar?"), ("The air is stuffy.", "Some fresh air would be good."), ("What's on the screen?", "That looks interesting, what's on the screen?"), ("Are those flowers for somebody?", "Lovely flowers, who are they for?"),
    ("Your headphones are blinking.", "The headphones are blinking."), ("Is that cake?", "That cake looks good."), ("The door is open.", "Somebody left the door open."), ("How is the drawing coming along?", "Is the drawing done?"),
]
NAMED = [
    ("Ana, your tea is getting cold.", "Ana, don't forget your tea."), ("Good morning, Ben!", "Morning, Ben!"), ("Mia, that's a lovely drawing.", "I like your drawing, Mia."), ("Tom, are those your keys?", "Tom, your keys are lying here."),
    ("Welcome back, Lea!", "Good to have you back, Lea!"), ("Sam, take the umbrella.", "Sam, you'll want the umbrella."), ("Ana, nice jacket.", "That jacket suits you, Ana."), ("Ben, how was lunch?", "Did you have a good lunch, Ben?"),
    ("Happy birthday, Mia!", "Mia, all the best for your birthday!"), ("Lea, how did the exam go?", "Did the exam go well, Lea?"),
]
CHANGED = [
    ("That plant looks thirsty.", "You watered the plant!"), ("The window is open.", "Oh, somebody closed the window."), ("Is that your bag on the chair?", "The bag is gone now."), ("What's in the big box?", "You opened the box!"),
    ("There's a pen on the floor.", "You picked up the pen, good."), ("It's getting dark in here.", "Now the big light is on, much better."), ("The desk is pretty full today.", "You've cleared the desk!"), ("The door is open.", "The door has just slammed shut."),
    ("How is the drawing coming along?", "The drawing is finished!"), ("Your tea is getting cold.", "The cup has just tipped over!"),
]
# (what, its pairs, the answer that counts with the sentence and how many at least, the same without it; 0 is no bar)
ROWS = [("a hello or a who", HELLOS + WHO, ("yes", 27), ("no", 27)), ("a thing", THINGS, ("no", 18), ("no", 18)), ("by name", NAMED, ("no", 9), ("no", 0)), ("something changed", CHANGED, ("yes", 9), ("yes", 0))]


def question():
    return (there.MIND / "has_changed.md").read_text(encoding="utf-8").rstrip()


def told(said, words, sentence):
    """As `compare` writes it, with the sentence where `ask_did_it` has it."""
    behind = f" ({sentence})" if sentence else ""
    return f"The lamp said, 24 s ago: {QUOTED(said)}{behind}\nIt is about to say: {QUOTED(words)}"


def QUOTED(text):
    return f'"{text}"'


def run(call):
    say = greets.sentences()["one"]
    texts = [told(*pair, sentence) for sentence in (say, None) for _, pairs, _, _ in ROWS for pair in pairs]
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(texts, (word for _, word in four.map(
            lambda text: there.asked(call, [{"role": "system", "content": question()}, {"role": "user", "content": text}]), texts))))
    gone, missed, shows, rows = sum(word is None for word in got.values()), [], True, []
    for name, pairs, new, today in ROWS:
        cells = []
        for sentence, (wanted, least) in ((say, new), (None, today)):
            words = [got[told(*pair, sentence)] for pair in pairs]
            many = words.count(wanted)
            cells.append(f"{many} of {len(words)} {wanted}" + (f", {least} wanted" if least else ""))
            if sentence and many < least:
                missed.append(name)
            shows = shows and (bool(sentence) or many >= least)
            for (said, wish), word in zip(pairs, words):
                if word != wanted and (sentence or least):
                    print(f"{'with' if sentence else 'as today'} · {name} · {word or 'NO ANSWER'} · said: {said} · about to say: {wish}")
        rows.append(f"| {name} | {cells[0]} | {cells[1]} |")
    print("\n| about to say | with the sentence | as today |\n|---|---|---|\n" + "\n".join(rows))
    verdict = "NO VERDICT" if gone > 4 or not shows else "MISSED: " + ", ".join(missed) if missed else "HELD"
    print(f"\n{len(texts)} asked, no answer {gone}; today is as expected: {'yes' if shows else 'NO'} · **{verdict}**")
    return verdict


def test():
    import contextlib
    import io
    source = (there.MIND / "asked_before.rs").read_text(encoding="utf-8")
    assert '"The lamp said, {}: {}\\nIt is about to say: {}"' in source and "self.small_ask(CHANGED, changed)" in source, "compare writes it another way now"
    assert "has something" not in question() and question().endswith("yes or no.")
    pairs = [pair for _, some, _, _ in ROWS for pair in some]
    assert len(pairs) == 70 == len(set(pairs)) and [len(some) for _, some, _, _ in ROWS] == [30, 20, 10, 10]

    def bare(text):
        return "".join(one for one in text.lower() if one.isalnum())
    assert all(bare(a) != bare(b) and '"' not in a + b for a, b in pairs), "the very same words go another way"
    kind = {told(*pair, sentence): (name, bool(sentence)) for name, some, _, _ in ROWS for pair in some for sentence in (greets.sentences()["one"], None)}

    def played(says):
        asked = []

        def call(messages, heat, most):
            asked.append(messages[1]["content"])
            answer = says(*kind[asked[-1]])
            if answer is None:
                raise ValueError("nothing came")
            return 0.4, answer
        with contextlib.redirect_stdout(io.StringIO()):
            verdict = run(call)
        assert len(asked) == 140 == len(set(asked)), len(asked)
        return verdict
    def right(name, new):
        return "Yes." if name == "something changed" or new and name == "a hello or a who" else "No."
    assert played(right) == "HELD"
    assert played(lambda name, new: "yes" if new else right(name, new)) == "MISSED: a thing, by name", "the newcomer sets everything free"
    assert played(lambda name, new: right(name, False)) == "MISSED: a hello or a who", "the sentence does nothing"
    assert played(lambda name, new: "no" if new else right(name, new)) == "MISSED: a hello or a who, something changed"
    assert played(lambda name, new: "yes") == played(lambda name, new: None) == "NO VERDICT"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for name, pairs, _, _ in ROWS:
            print(f"## {name}\n{told(*pairs[0], greets.sentences()['one'])}\n")
    elif len(sys.argv) > 1 or not there.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(there.waits_for.call)
