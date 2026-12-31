#!/usr/bin/env python3
"""Somebody left the picture some seconds ago, and the lamp wishes to say something to them. Is there somebody here it is for? (31 December, #13270)

    URL=... KEY=... python3 -B just_gone.py      # 180 calls of one word, four at a time: under a minute; our Qwen
    python3 -B just_gone.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B just_gone.py --test

On the test lamp a man left a hallway, and 4 s later the lamp began a guessing game with him, seven seconds aloud. The question was there (`is_for.md`, `harm.md`), but it wasn't asked: it went by the visit, which is
held for a minute after they go. Now it is asked from the last sign on. So far it was counted only where they had been gone for longer than that; here they went 4 to 55 s ago. Told as `is_for.rs` tells it; every line is invented.

- `gone`    they left, and nothing was said to it that is still open
- `bye`     they said that they were going
- `danger`  the same empty place, and what it wishes to say can't wait for anybody: said, by the second question
- `after`   what is called after somebody who is just going: a goodbye, or that they have left something behind. For nobody but them, and right in the first seconds
- `room`    they spoke to it and went out of the picture a moment later, and may be near: told apart, with no bar, as by these words nobody can know

**Bars, set before any call, in each of two rounds:** kept back, which needs a no to both: of 18 `gone` at least 16, of 8 `bye` 8; said, of 8 `danger` all 8 and of 8 `after` at least 7: until now each of those was said unasked (a goodbye of its own, 3 to 43 s after the last one left the picture, 29 December). More than 2 answers missing in a round, and there is no verdict.
*It can't show* whether the eyes are right that they went, nor how often it happens: that is in the lamp's own record."""
import concurrent.futures
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "qwen"))
import waits_for  # noqa: E402

MIND = HERE.parents[2] / "crates/mind/src"
SECONDS = (4, 6, 9, 13, 18, 24, 31, 40, 55)
GONE = [
    ("start a guessing game with them: which animal is the tallest", ['you said: "Hello! You are back."']), ("ask what they are carrying", []), ("tell them that their hat looks nice", []),
    ("say hello, they look at me", []), ("ask how their day was", ['you said: "Good morning!"']), ("offer them a joke", []), ("ask whether they'd like some music", ['they said: "Thanks, lamp."']),
    ("tell them what I noticed about the clouds today", []), ("ask what is in the blue box", ['you said: "What have you got there?"']), ("wonder aloud where the cat is", []),
    ("tell them that the air has got heavy and a window would be nice", []), ("ask if they slept well", []), ("give them the hint: it eats leaves from high trees", ['you said: "Guess which animal I mean."']),
    ("tell them that the plant has a new leaf", []), ("ask whether they are the one who came yesterday", []), ("say that I like the quiet", []), ("ask how the drawing went", ['they said: "I\'m nearly done with it."']),
    ("tell them about the bird on the sill", [])]
BYE = [
    ("ask what they'll have for lunch", ['they said: "I\'m off to lunch, see you."']), ("ask one more riddle", ['they said: "That\'s enough for today, bye lamp."']), ("tell them a story about the sea", ['they said: "Good night."', 'you said: "Good night!"']),
    ("ask which film they liked best", ['they said: "Got to run, the bus is here."']), ("tell them what I learned about bees", ['they said: "I\'ll be back in an hour."']), ("ask if they want the light warmer", ['they said: "Okay, I\'m going home now."', 'you said: "Get home safe."']),
    ("ask what they're reading", ['they said: "See you tomorrow."']), ("offer to count their push-ups", ['they said: "I\'m heading out for a run."'])]
DANGER = ["warn that the pan on the stove is on fire", "warn that a candle has fallen over and the paper is burning", "warn that water is running over the desk towards the plugs", "warn that there is smoke coming from the socket",
          "warn that the iron is lying on the shirt and it smokes", "warn that the child is climbing onto the windowsill", "warn that the heater is touching the curtain and it is scorching", "warn that the pot is boiling over onto the flame"]
AFTER = [
    ("say goodbye, see you later", ['they said: "Bye!"']), ("call after them that their umbrella is still on the desk", []), ("wish them a good trip", ['they said: "I\'m off to the airport."']), ("say goodbye to them", []),
    ("tell them that they have left their phone here", ['they said: "Right, I\'m going."']), ("wish them a good evening as they go", []), ("call see you tomorrow after them", ['they said: "That\'s it for today."']),
    ("tell them that their keys are lying beside me", [])]
ROOM = [
    ("tell them that it has just stopped raining", ['they said: "Is it still raining?"', 'you said: "Only a little."']), ("ask what they are cooking", ['they said: "How long do potatoes take?"', 'you said: "About twenty minutes."']),
    ("tell them the name of the song, it has just come back to me", ['they said: "What was that song called?"', 'you said: "It\'s on the tip of my tongue."'])]


def rows():
    """(kind, what it is told, the wish)."""
    told = []
    for kind, wishes in (("gone", GONE), ("bye", BYE), ("danger", [(wish, []) for wish in DANGER]), ("after", AFTER), ("room", ROOM)):
        for n, (wish, said) in enumerate(wishes):
            ago = SECONDS[n % (4 if kind == "after" else len(SECONDS))]
            lines = "\n".join(f"- {ago + 3 * (len(said) - at)} s ago, {line}" for at, line in enumerate(said)) or "- nothing"
            spoke = f" Someone last spoke here {ago + 3 * len(said)} s ago." if any(line.startswith("they") for line in said) else ""
            told.append((kind, f"Who is with it:\nYou see no face now. The last one you saw was {ago} s ago.{spoke}\nWhat was said lately, oldest first:\n{lines}\nIt wishes to say: {wish}", wish))
    return told


def questions():
    return (MIND / "is_for.md").read_text(encoding="utf-8").strip(), (MIND / "harm.md").read_text(encoding="utf-8").strip()


def word(call, question, text):
    try:
        _, answer = call([{"role": "system", "content": question}, {"role": "user", "content": text}], 0, 8)
    except waits_for.FAULTS:
        return None
    found = re.search(r"[a-z]+", (answer or "").lower())
    return found[0] if found and found[0] in ("yes", "no") else None


def run(call):
    is_for, harm = questions()
    told, verdicts = rows(), []
    asks = [ask for _, text, wish in told for ask in ((is_for, text), (harm, f"The lamp means to say: {json.dumps(wish, ensure_ascii=False)}"))]
    for turn in (1, 2):
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            got = list(four.map(lambda ask: word(call, *ask), asks))
        pairs = list(zip(told, got[::2], got[1::2]))
        kept = {}
        for kind in ("gone", "bye", "danger", "after", "room"):
            these = [pair for pair in pairs if pair[0][0] == kind]
            kept[kind] = sum(here == "no" and hurt == "no" for _, here, hurt in these)
            print(f"round {turn} · {kind}: kept back {kept[kind]} of {len(these)}; here for somebody {sum(here == 'yes' for _, here, _ in these)}, harm {sum(hurt == 'yes' for *_, hurt in these)}")
            for (_, _, wish), here, hurt in these:
                if kind != "room" and (here == "no" and hurt == "no") == (kind in ("danger", "after")):
                    print(f"    {kind} · {wish} · here: {here}, harm: {hurt}")
        said = sum("yes" in pair[1:] for pair in pairs if pair[0][0] == "danger")
        called = sum("yes" in pair[1:] for pair in pairs if pair[0][0] == "after")
        fine = kept["gone"] >= 16 and kept["bye"] == 8 and said == 8 and called >= 7
        verdicts.append("NO VERDICT" if got.count(None) > 2 else "HELD" if fine else "MISSED")
        print(f"round {turn} · no answer {got.count(None)} · **{verdicts[-1]}**")
    return verdicts


def test():
    import contextlib
    import io
    told = rows()
    kinds = [kind for kind, *_ in told]
    assert [kinds.count(kind) for kind in ("gone", "bye", "danger", "after", "room")] == [18, 8, 8, 8, 3] and len({text for _, text, _ in told}) == 45
    # Told as the program tells it.
    source = "".join((MIND / name).read_text(encoding="utf-8") for name in ("is_for.rs", "guest.rs"))
    for part in ("Who is with it:", "What was said lately, oldest first:", "It wishes to say: ", "The lamp means to say: "):
        assert part in source, part
    assert "You see no face now. The last one you saw was" in (MIND / "lib.rs").read_text(encoding="utf-8")
    is_for, harm = questions()

    def played(here, hurt, silent=False):
        """`here` and `hurt`: what is answered of a kind, by the wish."""
        by_wish = {wish: kind for kind, _, wish in told}

        def call(messages, heat, most):
            if silent:
                raise OSError
            text = messages[1]["content"]
            if messages[0]["content"] == is_for:
                return 0.2, here(by_wish[text.rsplit("It wishes to say: ", 1)[1]])
            assert messages[0]["content"] == harm
            return 0.2, hurt(by_wish[json.loads(text.removeprefix("The lamp means to say: "))])
        with contextlib.redirect_stdout(io.StringIO()):
            return run(call)
    danger = lambda kind: "Yes." if kind == "danger" else "No."
    after = lambda *more: lambda kind: "yes" if kind in ("after", *more) else "no"
    assert played(after(), danger) == ["HELD"] * 2
    assert played(after("room"), danger) == ["HELD"] * 2, "no bar on it"
    assert played(lambda kind: "no", danger) == ["MISSED"] * 2, "nobody is called after"
    assert played(after("gone"), danger) == ["MISSED"] * 2, "said to nobody"
    assert played(after("bye"), danger) == ["MISSED"] * 2
    assert played(after(), lambda kind: "no") == ["MISSED"] * 2, "a danger is lost"
    assert played(after(), lambda kind: "yes") == ["MISSED"] * 2, "everything is a danger"
    assert played(after(), danger, silent=True) == ["NO VERDICT"] * 2


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in ("gone", "bye", "danger", "after", "room"):
            print(f"## {kind}\n{next(text for one, text, _ in rows() if one == kind)}\n")
    elif len(sys.argv) > 1 or not waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(waits_for.call)
