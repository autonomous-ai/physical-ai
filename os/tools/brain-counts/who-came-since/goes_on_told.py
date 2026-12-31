#!/usr/bin/env python3
"""Others talked near the lamp, and somebody else has come since. Does "is that talk still going on?" need to be told that? (31 December, #13270)

    URL=... KEY=... python3 -B goes_on_told.py      # 200 calls of one word, four at a time: about a minute; our Qwen
    python3 -B goes_on_told.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B goes_on_told.py --test

In films before the test lamp five hellos were held because "others are talking": one line was a minute and more old, and whoever had said it had gone. The question (`guest.md`) gets each line, to whom it was said and how
long ago, and not that who is in view now came later. That is known (`before_whom.rs`). Here the same lines are asked about without that sentence and with it. Every line is invented.

- `came`    the last word is 35 to 110 s old, and the only one in view came after it: the talk is over, or it is somebody else's
- `joined`  the last word is 4 to 25 s old, or one waits for the other, and one more has come to them: it goes on
- `soon`    the last word is 4 to 25 s old and the only one in view came after it: no bar, as whoever talked may be out of the picture and near

**Bars, set before any call, in each of two rounds, with the sentence:** of 20 `came` at least 17 "no", and at least 4 more than without it; of 20 `joined` at least 18 "yes", and at most one fewer than without it.
Does `came` get its 17 without the sentence too, then it isn't needed, and nothing is built. What has no answer is asked once more. Is one that a bar counts still missing then, there is no verdict: four lost ones alone could make it "held" (Customize on #13331).
*It can't show* whether the eyes knew that it was somebody else: they say so only when they are sure."""
import concurrent.futures
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

MIND = HERE.parents[2] / "crates/mind/src"
ONE = "The one in view now wasn't in view then."
MORE = "At least one of those in view now wasn't in view then."
TALKS = [
    ("Did you send the drawing to the printer?", "Yes, this morning."), ("We could eat on the roof today.", "If it stays dry, sure."), ("The blue one is too dark for the wall.", "Then take the grey one."),
    ("How was the train?", "Full, I stood the whole way."), ("I still need two people for Saturday.", "Ask Tom, he's free."), ("Who has the key to the store room?", "It hangs by the door."),
    ("That meeting could have been a letter.", "They all could."), ("My sister is moving to the coast.", "Lucky her."), ("The new chairs come on Friday.", "At last, my back hurts."), ("Is there any milk left?", "Half a bottle."),
    ("I read that book in one night.", "The ending got me."), ("We should paint this corner.", "In white, please."), ("The bike has a flat tyre again.", "Take mine."), ("He says that it takes two weeks.", "He said that last month."),
    ("Which size do you need?", "The large one."), ("I left my coat at the café.", "They keep them behind the bar."), ("The lift is broken.", "Since yesterday, I think."), ("Shall we take the early flight?", "Not before six, please."),
    ("Her talk was really good.", "The pictures too."), ("Can you hold this end?", "Got it, pull.")]
WAIT = {3: ("Which page was it on?", "Hold on, I'll look it up."), 9: ("What did he write back?", "One second, I'm opening it."), 15: ("Is the number still the same?", "Wait, let me check my phone.")}
LATE = (35, 40, 48, 57, 65, 72, 80, 90, 100, 110)
FRESH = (4, 6, 8, 10, 12, 14, 16, 18, 21, 25)


def ago(seconds):
    return f"{seconds} s ago" if seconds < 60 else f"{seconds // 60} min ago"


def rows():
    """(kind, what it is told without the sentence, the sentence)."""
    told = []
    for kind, ages, since in (("came", LATE, ONE), ("joined", FRESH, MORE), ("soon", FRESH, ONE)):
        for n, talk in enumerate(TALKS):
            last = ages[n % len(ages)]
            if kind == "joined" and n in WAIT:
                talk, last = WAIT[n], 30
            lines = "\n".join(f'- {ago(last + 4 * (1 - at))}, to another person: "{words}"' for at, words in enumerate(talk))
            told.append((kind, f"Said:\n{lines}", since))
    return told


def word(call, question, text, again=True):
    try:
        _, answer = call([{"role": "system", "content": question}, {"role": "user", "content": text}], 0, 8)
    except waits_for.FAULTS:
        return word(call, question, text, False) if again else None
    found = re.search(r"[a-z]+", (answer or "").lower())
    return found[0] if found and found[0] in ("yes", "no") else None


def run(call):
    question, told, verdicts = (MIND / "guest.md").read_text(encoding="utf-8").strip(), rows(), []
    # `soon` has no bar: only with the sentence.
    asks = [(kind, how, text + (f"\n{since}" if how else "")) for kind, text, since in told for how in (False, True) if how or kind != "soon"]
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: word(call, question, ask[2]), asks))
        count = lambda kind, how, what: sum(one == what for one, ask in zip(got, asks) if ask[:2] == (kind, how))
        came, came_with = count("came", False, "no"), count("came", True, "no")
        joined, joined_with = count("joined", False, "yes"), count("joined", True, "yes")
        print(f"round {turn} · came, over: {came} of 20 without, {came_with} with · joined, goes on: {joined} without, {joined_with} with · soon, over: {count('soon', True, 'no')} of 20 with · no answer {got.count(None)}")
        for one, (kind, how, text) in zip(got, asks):
            if how and (kind, one) in (("came", "yes"), ("joined", "no")):
                print(f"    {kind} · {one} · {text.splitlines()[-2]}")
        if any(one is None and ask[0] != "soon" for one, ask in zip(got, asks)):
            verdicts.append("NO VERDICT")
        elif came >= 17:
            verdicts.append("NOT NEEDED")
        else:
            verdicts.append("HELD" if came_with >= 17 and came_with >= came + 4 and joined_with >= 18 and joined_with >= joined - 1 else "MISSED")
        print(f"round {turn} · **{verdicts[-1]}**")
    return verdicts


def test():
    import contextlib
    import io
    told = rows()
    assert [sum(kind == one for kind, *_ in told) for one in ("came", "joined", "soon")] == [20] * 3 and all("\n- " in text for _, text, _ in told)
    # Told as the program tells it.
    guest, before = ((MIND / name).read_text(encoding="utf-8") for name in ("guest.rs", "before_whom.rs"))
    assert 'format!("Said:\\n{said}")' in guest and '"to another person"' in guest and ONE in before and MORE in before

    def played(plain, with_it, silent=False, lost=()):
        """`plain` and `with_it`: what is answered by the kind of row."""
        kinds = {text: kind for kind, text, _ in told if kind != "soon"}

        def call(messages, heat, most):
            if silent or messages[1]["content"] in lost:
                raise OSError
            text = messages[1]["content"]
            for since in (ONE, MORE):
                if text.endswith(since):
                    return 0.2, with_it("came" if since == ONE else "joined")
            return 0.2, plain(kinds[text])
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    right = lambda kind: "No." if kind == "came" else "Yes."
    assert played(lambda kind: "yes", right) == ["HELD"] * 2
    assert played(right, right) == ["NOT NEEDED"] * 2
    assert played(lambda kind: "yes", lambda kind: "yes") == ["MISSED"] * 2, "it helps nobody"
    assert played(lambda kind: "yes", lambda kind: "no") == ["MISSED"] * 2, "it breaks into a talk"
    assert played(right, right, silent=True) == ["NO VERDICT"] * 2
    assert played(right, right, lost=[text for kind, text, _ in told if kind == "came"][:1]) == ["NO VERDICT"] * 2, "one lost answer"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in ("came", "joined", "soon"):
            print(f"## {kind}\n{next(chr(10).join(row[1:]) for row in rows() if row[0] == kind)}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
