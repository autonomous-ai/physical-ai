#!/usr/bin/env python3
"""Somebody says "Hold on" beside a lamp that only moves. Does the judge know whom it was for? (31 December, #13331, row 6)

    URL=... KEY=... python3 -B whose_wait.py      # 288 calls of one word, four at a time: some two minutes; our Qwen
    python3 -B whose_wait.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B whose_wait.py --test

In an hour among people two such words between them were kept as told to the lamp, and the next murmur was its "go on". Now the line's end is asked about: whom was it for? The judge was told that the sound was "much like stop or wait", and that it is
`wait` if they want it to hold on, which nearly names the answer (Reviewer 1, 8243801010). `told` is what the program tells it now (`still_by_words` in `crates/mind/src/for_me.rs`), `before` what it told until then. Both texts are read out of the program.
The question is `for_me.md`, as the program puts it to the same model where the lamp went still. All lines are made up.

- `others`  two people talk, or somebody is on the phone, and the "wait" goes on with that: any answer but `wait`, `stop` and `lamp`
- `lamp`    nobody has said anything for a while, somebody looks at the lamp, or had just spoken of its moving: `wait`, `stop` or `lamp`. All three leave it standing
- `alone`   nothing was said before and nobody is in view: nobody could tell. Only shown, no bar

**Bars, set before any call, in each of two rounds, all of them told:** `others` at least 20 of 24, and at least 6 more than before; `lamp` at least 18 of 20. Has `before` 20 and more of `others` right with 18 of `lamp`, the new text isn't needed.
What has no answer is asked once more; is one still missing then, there is no verdict.
*It can't show* how often what was said before is in the list: on the lamp the words of people further away are often missing, and then it is `alone`."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

MIND = HERE.parents[2] / "crates/mind/src"
QUESTION = (MIND / "for_me.md").read_text(encoding="utf-8").strip()
WAITS = ["Hold on.", "Wait.", "Wait a second.", "Hang on.", "Hold on, hold on.", "One moment.", "Wait, wait.", "Hold on a minute."]
STANDS = ("wait", "stop", "lamp")
OTHER = ("person", "phone", "self", "pet", "radio")
# What was said before it, oldest first: (who, words).
TALKS = [
    [("voice A", "Can you send me the second page?"), ("voice B", "I'm opening it now.")], [("voice A", "So we take the train at six."), ("voice B", "No, at seven.")],
    [("somebody", "Did you lock the door?"), ("somebody", "I think so.")], [("voice A", "Then you turn it to the left."), ("voice B", "Like this?")],
    [("somebody", "Yes, I'm still in the office."), ("somebody", "Mhm. No, the other number.")], [("somebody", "What was the name again?"), ("somebody", "With a K or a C?")],
    [("voice A", "I'll put the box over there."), ("voice B", "It's heavier than it looks.")], [("voice A", "And then she just walked out."), ("voice B", "She did what?")],
    [("somebody", "Shall we order now?"), ("somebody", "I'd like the soup.")], [("somebody", "Yes, hello, I'm calling about the invoice."), ("somebody", "It's the one from March.")],
    [("voice A", "The blue cable goes in first."), ("voice B", "I've got the red one.")], [("voice A", "Are you coming down for lunch?"), ("voice B", "In five minutes.")]]
TO_LAMP = [
    [], [("somebody", "Look, the lamp is moving.")], [("somebody", "Why is the lamp turning round?")], [("somebody", "It's nodding again.")], [("somebody", "Hey, where are you looking?")],
    [("somebody", "The lamp is about to knock over my cup.")], [("somebody", "Let me clean the lamp for a second.")], [("somebody", "I want to take a picture of the lamp.")], [("somebody", "Careful, lamp, there's a cable.")], [("somebody", "Now it's looking at me.")]]


def texts():
    """What the program tells of it, now and before: read where it stands."""
    source = (MIND / "for_me.rs").read_text(encoding="utf-8")
    found = {}
    for form, begins in (("told", "if heard.sounds.still_by_words {"), ("before", "} else if heard.sounds.stop {")):
        part = source[source.index(begins):]
        literal = re.search(r'text\.push_str\(\s*"((?:[^"\\]|\\.)*)"', part, re.S)[1]
        found[form] = re.sub(r"\\\n\s*", "", literal).replace('\\"', '"').replace("\\n", "\n")
    found["before"] += "For anything else answer as ever.\n"
    return found


def rows():
    """(kind, form, what it is told)."""
    told, says = [], texts()

    def ask(kind, n, before, view, facing, words):
        lines = "".join(f'- {4 + 5 * (len(before) - 1 - at) + n % 3} s ago, {who} said: "{said}"\n' for at, (who, said) in enumerate(before)) or "- nothing\n"
        for form in ("before", "told"):
            told.append((kind, form, f'{view}\n{facing}Said before, oldest first:\n{lines}{says[form]}Just now, somebody said: "{words}"'))
    for n in range(24):
        ask("others", n, TALKS[n % 12], ("In view: nobody.", "In view: two people.")[n // 12], "", WAITS[(n + n // 12) % 8])
    for n in range(20):
        facing = "The one who spoke turned to you as they began.\n" if n % 10 == 0 or n >= 10 else ""
        ask("lamp", n, TO_LAMP[n % 10], "In view: one person.", facing, WAITS[(n + n // 10) % 8])
    for n in range(28):
        ask("alone", n, [], ("In view: nobody.", "In view: two people.", "In view: three people.", "Your camera is shut, so you can't see who is here.")[n % 4], "", WAITS[(n // 4) % 8])
    return told


def word(call, text):
    for _ in range(2):
        try:
            _, answer = call([{"role": "system", "content": QUESTION}, {"role": "user", "content": text}], 0, 8)
        except waits_for.FAULTS:
            continue
        found = re.fullmatch(r"\W*([a-z]+)\W*", (answer or "").lower())
        if found and found[1] in STANDS + OTHER:
            return found[1]
    return None


def run(call):
    asks, verdicts = rows(), []
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: word(call, ask[2]), asks))
        done = {}
        for kind, of in (("others", 24), ("lamp", 20), ("alone", 28)):
            wanted = STANDS if kind == "lamp" else OTHER
            for form in ("before", "told"):
                these = [one for one, ask in zip(got, asks) if ask[:2] == (kind, form)]
                done[kind, form] = sum(one in wanted for one in these)
                print(f"round {turn} · {kind} · {form}: {done[kind, form]} of {of} " + ("let go" if wanted == OTHER else "kept") + " · " + ", ".join(f"{one} {these.count(one)}" for one in sorted(set(map(str, these)))))
        for one, (kind, form, text) in zip(got, asks):
            if form == "told" and kind != "alone" and one not in (STANDS if kind == "lamp" else OTHER):
                print(f"    {kind} · {one} · {text.rsplit('said: ', 1)[1]}")
        lost = got.count(None)
        fine = done["others", "told"] >= 20 and done["others", "told"] >= done["others", "before"] + 6 and done["lamp", "told"] >= 18
        needless = done["others", "before"] >= 20 and done["lamp", "before"] >= 18
        verdicts.append("NO VERDICT" if lost else "NOT NEEDED" if needless else "HELD" if fine else "MISSED")
        print(f"round {turn} · no answer {lost} · **{verdicts[-1]}**")
    return verdicts


def test():
    import contextlib
    import io
    says = texts()
    assert says["told"].startswith("You were moving a little") and says["told"].endswith("answer as ever.\n")
    assert says["before"].startswith("Something in the sound") and "answer wait" in says["before"]
    asks = rows()
    assert len(asks) * 2 == 288 and len({text for _, _, text in asks}) == len(asks), "each row is asked once"
    of = {text: ask for *ask, text in asks}

    def played(says):
        with contextlib.redirect_stdout(io.StringIO()):
            return run(lambda sent, *_: (0.3, says(*of[sent[1]["content"]])))
    good = lambda kind, form: "wait" if kind == "lamp" or form == "before" else "Person."
    assert played(good) == ["HELD"] * 2
    assert played(lambda kind, form: "wait" if kind == "lamp" else "phone") == ["NOT NEEDED"] * 2
    assert played(lambda kind, form: "wait") == ["MISSED"] * 2
    assert played(lambda kind, form: "person" if form == "told" else "wait") == ["MISSED"] * 2, "the lamp's own is lost"
    assert played(lambda kind, form: "" if kind == "alone" else good(kind, form)) == ["NO VERDICT"] * 2


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in ("others", "lamp", "alone"):
            for form in ("before", "told"):
                print(f"## {kind}, {form}\n{next(text for one, how, text in rows() if (one, how) == (kind, form))}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
