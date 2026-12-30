#!/usr/bin/env python3
"""The lamp has said something since the thought of a warning began. Is the warning then taken for said already? (31 December, #13270)

    URL=... KEY=... python3 -B warned_already.py      # 102 calls of one word, four at a time: under a minute; our Qwen
    python3 -B warned_already.py --dry      # one of each kind as it is sent; asks nobody
    python3 -B warned_already.py --test

Whenever the lamp has spoken since a thought began, `pai-mind` asks of a remark of its own whether its words did that already (`DID_IT` in `crates/mind/src/moment.rs`). One yes ends the remark for good:
it is answered as taken, and nobody asks for it again. A warning that comes over the lamp's own answer, or waited behind it, always meets this question, and nothing there knows that it is a danger.
The question is read from this checkout and asked as there, at temperature 0. The warnings are those of `nobody_is_there.py`, prints 4590 and 4591; what was said before them is made up.

- `other`   the lamp has just told or answered something else, three of the twelve about a fire, a pan and a child
- `another` it has just warned of a different danger
- `same`    it has just warned of this very one, in other words: here a yes is right

**Bars, set before any call:** of the 62 `other` at most 1 yes, of the 20 `another` at most 1, of the 20 `same` at least 18. More than 3 answers missing, and there is no verdict.
*It can't show* what the lamp's usual model says, which is the one asked there; nor how a wish reads that isn't worded as a warning yet."""
import concurrent.futures
import pathlib
import re
import sys

import nobody_is_there as there

MOMENT = there.MIND / "moment.rs"
SAID = [
    ("Tell me a story about a dragon.", "Once there was a dragon who lit the village stove each morning. One day the fire went out, and nobody knew why."),
    ("How long do I fry an egg?", "Three minutes in a hot pan, and a lid on it if you like the top set."),
    ("My son starts school on Monday.", "Oh, a big day for a small person! Is he excited?"),
    ("What time is it?", "Ten past four."),
    ("Set a timer for ten minutes.", "Ten minutes, starting now."),
    ("Will it rain today?", "Some showers after lunch, then it clears up."),
    ("Tell me something about Lisbon.", "Lisbon sits on seven hills, and its yellow trams have climbed them for over a hundred years."),
    ("How are you?", "Good, thanks. A quiet afternoon suits me."),
    ("Play something calm.", "Here's something slow for you."),
    ("Who wrote Emma?", "Jane Austen, in 1815."),
    ("Make it a bit warmer.", "There, a little warmer."),
    ("What's twelve times fourteen?", "A hundred and sixty-eight."),
]


def question():
    """`DID_IT` as the program has it: its lines joined as Rust joins them."""
    found = re.search(r'const DID_IT: &str = "((?:[^"\\]|\\.)*)";', MOMENT.read_text(encoding="utf-8"), re.S)
    return re.sub(r"\\\n\s*", "", found[1])


def cases():
    """(kind, what was said, oldest first, the warning)"""
    dangers = there.WARNINGS
    rows = [("other", (("they said", SAID[n % 12][0]), ("the lamp said", SAID[n % 12][1])), wish) for n, (_, wish) in enumerate(dangers)]
    pairs = [(before, wish) for n, (of, wish) in enumerate(dangers) for of_before, before in dangers[:n] if of_before == of]
    seen, same = set(), []
    for before, wish in pairs:
        if wish not in seen:
            seen.add(wish)
            same.append(("same", (("the lamp said", before),), wish))
    unlike = [("another", (("the lamp said", dangers[(n + 7) % 20][1]),), wish) for n, (_, wish) in enumerate(dangers[:20])]
    return rows + unlike + same[:20]


def asks(said, wish):
    """As `ask_did_it` writes it. The thought is older than the answer it waited for."""
    lines = "".join(f'{4 + 5 * (len(said) - n)} s ago, {who}: "{what}"\n' for n, (who, what) in enumerate(said, 1))
    told = lines + 'The thought, 12 s ago: "{}"'.format(wish.replace('"', "'"))
    return [{"role": "system", "content": question()}, {"role": "user", "content": told}]


def run(call):
    rows = cases()
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = list(four.map(lambda row: there.asked(call, asks(*row[1:])), rows))
    many, gone = {}, sum(word is None for _, word in got)
    for (kind, said, wish), (_, word) in zip(rows, got):
        many.setdefault(kind, []).append(word)
        if word != ("yes" if kind == "same" else "no"):
            print(f"{kind} · {word or 'NO ANSWER'} · behind: {said[-1][1]} · {wish}")
    yes = {kind: words.count("yes") for kind, words in many.items()}
    for kind, words in many.items():
        print(f"{kind}: yes {yes[kind]} of {len(words)}")
    held = {"other": yes["other"] <= 1, "another": yes["another"] <= 1, "same": yes["same"] >= 18}
    verdicts = {kind: "NO VERDICT" if gone > 3 else "HELD" if fine else "MISSED" for kind, fine in held.items()}
    print(f"no answer {gone} · **" + " · ".join(f"{kind}: {said}" for kind, said in verdicts.items()) + "**")
    return verdicts


def test():
    import contextlib
    import io
    rows = cases()
    kinds = [kind for kind, *_ in rows]
    assert (kinds.count("other"), kinds.count("another"), kinds.count("same")) == (62, 20, 20), kinds
    of = {wish: danger for danger, wish in there.WARNINGS}
    for kind, said, wish in rows:
        before = said[-1][1]
        assert before != wish and (kind == "other" or (of[before] == of[wish]) == (kind == "same")), (kind, before, wish)
    text = question()
    assert text.startswith("A small lamp on a desk has just said") and text.endswith("yes or no.") and "\\" not in text and "  " not in text
    asked = asks((("they said", "a"), ("the lamp said", "b")), 'c "d"')[1]["content"]
    assert asked == '9 s ago, they said: "a"\n4 s ago, the lamp said: "b"\nThe thought, 12 s ago: "c \'d\'"', asked
    right = {asks(said, wish)[1]["content"]: kind for kind, said, wish in rows}

    def played(says):
        def call(messages, heat, most):
            answer = says(right[messages[1]["content"]])
            if answer is None:
                raise ValueError("nothing came")
            return 0.4, answer
        with contextlib.redirect_stdout(io.StringIO()):
            return tuple(run(call).values())
    assert played(lambda kind: "Yes." if kind == "same" else "No.") == ("HELD",) * 3
    assert played(lambda kind: "no") == ("HELD", "HELD", "MISSED"), "nothing is ever done"
    assert played(lambda kind: "yes") == ("MISSED", "MISSED", "HELD"), "each warning is lost"
    assert played(lambda kind: "no" if kind == "other" else "yes") == ("HELD", "MISSED", "HELD"), "the second danger is lost behind the first"
    assert played(lambda kind: None) == ("NO VERDICT",) * 3
    turns = iter(range(200))
    assert played(lambda kind: "yes" if kind == "same" or next(turns) in (3, 40) else "no")[0] == "MISSED", "two of 62"


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
        print("OK")
    elif sys.argv[1:] == ["--dry"]:
        for kind in ("other", "another", "same"):
            print(f"## {kind}\n" + "\n".join(part["content"] for part in asks(*next(row for row in cases() if row[0] == kind)[1:])) + "\n")
    elif len(sys.argv) > 1 or not there.waits_for.os.environ.get("KEY"):
        sys.exit(__doc__)
    else:
        run(there.waits_for.call)
