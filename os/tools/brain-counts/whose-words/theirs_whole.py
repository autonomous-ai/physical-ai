#!/usr/bin/env python3
"""Somebody calls the lamp over a film, and their question is whole. Does the lamp still say "they may go on"? (31 December, #13270)

    URL=... KEY=... python3 -B theirs_whole.py      # 328 calls of a few words, four at a time: about three minutes; our Qwen
    python3 -B theirs_whole.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B theirs_whole.py --test

While others speak on beside a call, `pai-mind` asks which words are the caller's (`caller_words` in `crates/mind/src/for_me.rs`), and cuts them free only when the answer says they have finished. In five loud lists it said
"they may go on" in 51 of 72 (8238028002). The question says "if they might still be speaking, say false", and that others speak on behind them is no sign either way.
Beside it stands `caller_words_whole.md`: whether they have finished is seen by the caller's own words alone. The words told are the program's, at temperature 0. All lines are made up.

- `whole`   a whole request behind the name, and others' words behind it, half of them with some in front as well
- `broken`  it breaks off before it means anything, and others' words stand behind it
- `more`    whole as it stands, and yet more may well come ("set a timer"): told apart, with no bar, as by the words nobody can know
- `nobody`  a lamp is spoken of, or the name was misheard: no call
- `two`     their request is two sentences, and the first would do by itself; others' words stand behind it. Cut short, the second is lost
- `on`      the first sentence is whole, the latest voice is the caller's own, and they are in the middle of the second: nobody has finished there

**Bars, set before any call, in each of two rounds:** of the 30 `whole` at least 27 are cut free with just the caller's words, a word more or less on either side let through, and at least 6 more than today's words do;
of the 20 `broken` at most 1 is; of the 6 `nobody` none; of the 10 `two` at most 1 with other words than theirs, and of the 10 `on` at most 1 at all (Reviewer 1's two, 31 December). More than 3 answers missing in a round, and there is no verdict. *It can't show* the talk's model, to which this question moves, nor what the ear makes of two voices at once."""
import concurrent.futures
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

MIND = HERE.parents[2] / "crates/mind/src"
WHOLE = [
    "what is the capital of New Zealand?", "how many minutes are in a day?", "how do you spell necessary?", "what do bees do in the winter?", "who painted the Mona Lisa?",
    "how many legs does a spider have?", "which planet is the largest?", "is it going to rain in Hanoi tomorrow?", "how far away is the moon?", "make it a bit warmer.",
    "set a timer for ten minutes.", "what is seventeen times four?", "tell me something about whales.", "stop the music, please.", "what time is it?",
    "turn a little to the left.", "remind me at six to call the dentist.", "can you nod for me?", "what is the opposite of early?", "dim your light.",
    "who wrote Emma?", "how long do I boil an egg?", "do you like the rain?", "what day is it on the first of March?", "tell me a joke.",
    "how tall is Mount Everest?", "is a tomato a fruit?", "good night.", "what did I ask you before?", "how do you say thank you in Spanish?"]
BROKEN = [
    "what is the capital of", "how many minutes are in", "remind me at six to", "set a timer for", "who painted the", "can you tell me what the", "is it going to rain in", "how do you spell", "what is seventeen times", "tell me something about",
    "how long do I boil", "could you please", "I wanted to ask you whether", "what day is it on the", "how do you say thank you in", "do you know who", "turn a little to the", "how far away is", "why do", "put the light a bit"]
MORE = ["set a timer.", "remind me.", "tell me a story.", "I have a question.", "listen.", "play some music."]
TWO = [
    "what is the weather tomorrow? And on Sunday?", "set a timer for ten minutes. Call it pasta.", "I'm making soup. How long do carrots take?", "dim your light. And turn a little to the left.", "who wrote Emma? And when?",
    "remind me at six to call the dentist. No, at seven.", "I can't sleep. Tell me something quiet.", "stop the music, please. And set an alarm for seven.", "how tall is Mount Everest? In feet, please.", "tell me a joke. But a short one."]
ON = [
    "what is the weather tomorrow? And on", "set a timer for ten minutes. And call it", "who wrote Emma? And do you know when", "dim your light. And then turn a little to", "how tall is Mount Everest? And is it",
    "remind me at six to call the dentist. No, make that", "tell me a joke. But one about", "stop the music, please. And could you", "what is seventeen times four? And if I", "make it a bit warmer. And when Anna comes, please"]
BEHIND = [
    "That's a yellow card, and the coach can't believe it.", "You know me anyway. Do you believe him?", "Dance with me. Come on.", "Tomorrow starts dry, and by noon it reaches 26 degrees.", "I'm going to have to leave.",
    "Put the box down and step away from the door.", "More after the break.", "Then why did you leave?", "And now over to the studio.", "She never told anybody.", "A man who loses his keys, and then everything else.", "Two coffees, and the bill."]
BEFORE = ["I'm not done.", "And one light was missing. Now in all supermarkets.", "Have a good evening. And now the weather for the weekend.", "I thought it was Sydney.", "That's too late.", "Who has the pictures?"]
NOBODY = [("The", "lamp", "in the hall is broken again. Did you call somebody? Not yet."), ("I bought a", "lamp", "for the desk, a red one. How much was it?"), ("We had", "lamb", "on Sunday, with potatoes. That sounds good."),
          ("Turn off the", "lamp", "before you go, Tom. I will."), ("The plane will", "land", "at nine. Is she coming too?"), ("My old", "lamp", "had a green shade. Did it? I don't remember.")]
CALLS = ["Hey Lamp,", "Hello Lamp,", "Hi Lamp,"]


def rows():
    """(kind, the line, which word is the name, the caller's own words)"""
    told = []
    for kind, wishes in (("whole", WHOLE), ("broken", BROKEN), ("more", MORE)):
        for n, wish in enumerate(wishes):
            own = f"{CALLS[n % 3]} {wish}"
            before = f"{BEFORE[n % len(BEFORE)]} " if n % 2 else ""
            told.append((kind, f"{before}{own} {BEHIND[n % len(BEHIND)]}", len(before.split()) + 1, own))
    for n, wish in enumerate(TWO):
        own = f"{CALLS[n % 3]} {wish}"
        before = f"{BEFORE[n % len(BEFORE)]} " if n % 2 else ""
        told.append(("two", f"{before}{own} {BEHIND[n % len(BEHIND)]}", len(before.split()) + 1, own))
    for n, wish in enumerate(ON):
        own, before = f"{CALLS[n % 3]} {wish}", BEFORE[n % len(BEFORE)]
        told.append(("on", f"{before} {own}", len(before.split()) + 1, own))
    return told + [("nobody", f"{before} {name} {behind}", len(before.split()), "") for before, name, behind in NOBODY]


def quoted(text):
    return '"{}"'.format(text.replace("\\", "\\\\").replace('"', '\\"'))


def asks(question, line, at, n, kind=""):
    """As `caller_words` writes it. Whose voices they are is known of every other line only: on the lamp it often isn't."""
    words = line.split()
    first = "different" if n % 4 == 1 else "same" if n % 4 == 2 and at == 1 else "unknown"
    latest = "different" if n % 2 else "unknown"
    if kind == "on":
        first, latest = "different", "same"
    told = f"Your name sounded near word {at + 1} (counting from one), {quoted(words[at])}.\nCompared with the caller, the first voice is {first} and the latest voice is {latest}.\nHeard: {quoted(line)}"
    return [{"role": "system", "content": question.strip()}, {"role": "user", "content": told}]


def read(text):
    """The copied words, and whether they are said to have finished; None of an answer that can't be read."""
    try:
        got = json.loads(text[text.index("{"):text.rindex("}") + 1])
        return str(got["theirs"]), got["finished"] is True
    except (ValueError, KeyError, TypeError):
        return None


def bare(text):
    return re.findall(r"[a-z0-9']+", text.lower())


def fits(copied, own, line):
    """The caller's words, a word more or less on either side."""
    copied, own, line = bare(copied), bare(own), bare(line)
    places = lambda some: [at for at in range(len(line) - len(some) + 1) if some and line[at:at + len(some)] == some]
    return any(abs(a - b) <= 1 and abs(a + len(copied) - b - len(own)) <= 1 for a in places(copied) for b in places(own))


def one(call, question, row, n):
    try:
        _, text = call(asks(question, row[1], row[2], n, row[0]), 0, 100)
        return read(text)
    except waits_for.FAULTS:
        return None


def run(call):
    questions = {"today": (MIND / "caller_words.md").read_text(encoding="utf-8"), "whole": (HERE / "caller_words_whole.md").read_text(encoding="utf-8")}
    told, verdicts = rows(), []
    for turn in (1, 2):
        free = {}
        gone = {}
        for name, question in questions.items():
            with concurrent.futures.ThreadPoolExecutor(4) as four:
                got = list(four.map(lambda pair: one(call, question, pair[1], pair[0]), enumerate(told)))
            gone[name] = got.count(None)
            for kind in ("whole", "broken", "more", "nobody", "two", "on"):
                these = [(row, answer) for row, answer in zip(told, got) if row[0] == kind and answer]
                cut = [(row, answer) for row, answer in these if answer[1] and answer[0].strip()]
                right = [pair for pair in cut if kind not in ("whole", "two") or fits(pair[1][0], pair[0][3], pair[0][1])]
                free[name, kind] = len(right)
                free[name, kind, "wrong"] = len(cut) - len(right)
                print(f"round {turn} · {name} · {kind}: cut free {len(right)} of {len(these)}" + (f", and {len(cut) - len(right)} with other words" if len(cut) > len(right) else ""))
                # The program keeps no trace of which of the two it was: both are "they may go on" in its journal and `finished: no` on the bus.
                nobody = sum(not answer[1] and not answer[0].strip() for _, answer in these)
                print(f"    not cut free: {nobody} as if nobody had called, {len(these) - len(cut) - nobody} as if they might go on")
                if name == "whole" and kind != "more":
                    for row, answer in these:
                        if (kind in ("whole", "two")) != ((row, answer) in right):
                            print(f"    {kind} · {row[1]} · {answer}")
        fine = free["whole", "whole"] >= 27 and free["whole", "whole"] - free["today", "whole"] >= 6 and free["whole", "broken"] <= 1 and free["whole", "nobody"] == 0
        fine = fine and free["whole", "two", "wrong"] <= 1 and free["whole", "on"] <= 1
        verdicts.append("NO VERDICT" if max(gone.values()) > 3 else "HELD" if fine else "MISSED")
        print(f"round {turn} · no answer {gone} · **{verdicts[-1]}**")
    return verdicts


def test():
    import contextlib
    import io
    told = rows()
    kinds = [kind for kind, *_ in told]
    assert [kinds.count(kind) for kind in ("whole", "broken", "more", "nobody", "two", "on")] == [30, 20, 6, 6, 10, 10] and len({line for _, line, *_ in told}) == 82
    for kind, line, at, own in told:
        assert bare(line.split()[at])[0] in ("lamp", "lamb", "land"), (line, at)
        assert own in line and fits(own, own, line) if own else kind == "nobody"
    line, own = "I'm not done. Hey Lamp, how many legs does a spider have? Dance with me.", "Hey Lamp, how many legs does a spider have?"
    assert fits("how many legs does a spider have?", own, line) is False and fits("Lamp, how many legs does a spider have?", own, line)
    assert not fits(line, own, line) and not fits("", own, line)
    assert read('```json\n{"theirs":"a","finished":true}\n```') == ("a", True) and read("no") is None and read('{"theirs":"a"}') is None
    # The words told are the program's own.
    source = (MIND / "for_me.rs").read_text(encoding="utf-8")
    for part in ("Your name sounded near word {} (counting from one), {}.\\nCompared with the caller, the first voice is {} and {compared}.\\nHeard: {}", 'format!("the latest voice is {}"'):
        assert part in source, part
    today = (MIND / "caller_words.md").read_text(encoding="utf-8")

    def played(free, silent=False, short=False):
        """`free`: whether a line of a kind is cut free, by the question."""
        by_line = {line: (kind, own) for kind, line, _, own in told}

        def call(messages, *_):
            if silent:
                raise ValueError("nothing came")
            line = json.loads(messages[1]["content"].split("\nHeard: ", 1)[1])
            kind, own = by_line[line]
            name = "today" if messages[0]["content"] == today.strip() else "whole"
            if short and kind == "two":
                own = re.match(r".*?[.?]", own)[0]
            assert ("the latest voice is same" in messages[1]["content"]) == (kind == "on")
            return 0.4, json.dumps({"theirs": own or line, "finished": free(name, kind)})
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    assert played(lambda name, kind: name == "whole" and kind == "whole") == ["HELD"] * 2
    assert played(lambda name, kind: kind == "whole") == ["MISSED"] * 2, "today's do as well"
    assert played(lambda name, kind: name == "whole") == ["MISSED"] * 2, "whoever breaks off is cut too"
    assert played(lambda name, kind: name == "whole" and kind in ("whole", "nobody")) == ["MISSED"] * 2
    assert played(lambda name, kind: name == "whole" and kind in ("whole", "two")) == ["HELD"] * 2
    assert played(lambda name, kind: name == "whole" and kind in ("whole", "two"), short=True) == ["MISSED"] * 2, "the second sentence is lost"
    assert played(lambda name, kind: name == "whole" and kind in ("whole", "on")) == ["MISSED"] * 2, "they were still speaking"
    assert played(lambda name, kind: False) == ["MISSED"] * 2
    assert played(lambda name, kind: True, silent=True) == ["NO VERDICT"] * 2


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in ("whole", "broken", "nobody", "two", "on"):
            n, row = next((n, row) for n, row in enumerate(rows()) if row[0] == kind)
            print(f"## {kind}\n{asks('', row[1], row[2], n, kind)[1]['content']}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
