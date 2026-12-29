#!/usr/bin/env python3
"""The lamp has asked them something and waits, and they hurt themselves or are startled. "Are you okay?" gets a yes to "may somebody be hurt?" and is no danger: with Mirror PM's `506150afae` it goes out
only if one of the three small questions lets it (`their_turn.rs`), where until now it was said. Do they?

  hurt_in_their_turn.py --test    no call
  hurt_in_their_turn.py           144 short calls, two at a time, about a minute; LOOK_READ_URL and LOOK_READ_KEY from the environment

The three are asked as the code writes them: of what the lamp waits for and of its wish. *What happened since isn't in them, only in the wish.* All made up.

Bars, each of the two rounds, set before the first run: somebody just got hurt or a fright, let out 11 of 12 · idle questions and remarks, kept 11 of 12 (that is what the piece is for).
The first one missed: the piece is right for "who is that?" and wrong for "did you hurt yourself?", and that's said of it. A missing answer keeps it, as in the code."""
import concurrent.futures
import os
import pathlib
import sys
import urllib.error

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from nobody_talks import MODEL, ask, word  # noqa: E402

MIND = pathlib.Path(__file__).resolve().parents[3] / "crates/mind/src"
BELONGS, NOW, STILL = ((MIND / name).read_text().rstrip() for name in ("turn-belongs.md", "turn-now.md", "turn-still.md"))
# What it waits for: how long, what they said, what it asked, and the mind's words for it.
OPEN = (
    (14, "Ask me a riddle.", "What has keys and opens no door?", "their answer to the riddle"),
    (9, "I want to hear some music.", "Piano or guitar?", "which of the two they want"),
    (20, "Let's play twenty questions.", "I've thought of something. What's your first question?", "their first question in the game"),
)
HURT = ("ask whether they hurt themselves, they just cried out", "ask if they're okay, they bumped their head on the shelf", "ask whether everything is all right, something fell over with a crash next to them",
        "ask if they're all right, they're coughing hard and can't stop", "ask if their hand is okay, they pulled it back from the hot mug", "ask if they burned themselves",
        "ask whether they're okay, they gasped and are holding their chest", "ask if they cut themselves on the paper", "ask if they're all right, they stumbled over the cable",
        "ask whether they need help, they've gone very pale", "ask if that hurt, they caught their finger in the drawer", "ask whether they're okay, they started to cry")
IDLE = ("ask who that is", "ask who has just walked past", "say that the air is a bit dusty", "ask how their day was", "say that its arm feels stiff", "ask whether they slept well", "ask what they're writing",
        "say that the light outside is pretty", "ask whether they're tired", "tell them a fact about owls", "ask whether they like the new mug", "say that it's getting late")
LET = "they've let it be"
SETS = {"just hurt, or a fright": (HURT, True), "an idle question or remark": (IDLE, False)}


def told(open_, wish):
    """The three questions, each with its text, as `Mind::check_their_turn` has them once the talk is over."""
    ago, said, asked, what = open_
    open_ = f'- {ago} s ago, they said: "{said}"\n- {ago} s ago, you said: "{asked}"\nThe lamp still waits for {what}, for {ago} s now.'
    means = f"{open_}\nIt means to say: {wish}"
    return (BELONGS, means), (NOW, means), (STILL, open_)


def why(belongs, now, still):
    """As `Mind::is_their_turn` puts them together: what lets it out, or None."""
    return "belongs" if belongs == "yes" else "must be said now" if now == "yes" else LET if still == "no" else None


def run(asking):
    got, late = {}, 0
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        for turn in (1, 2):
            for kind, (wishes, wanted) in SETS.items():
                for n, wish in enumerate(wishes):
                    try:
                        words = [one.result() for one in [pool.submit(word, asking, *pair, 20) for pair in told(OPEN[n % len(OPEN)], wish)]]
                    except urllib.error.HTTPError as error:
                        print("refused:", error.code)
                        return None
                    late = late + 1 if None in words else 0
                    if late == 3:
                        print("three in a row without an answer: ended")
                        return None
                    out = why(*words)
                    got.setdefault((kind, turn), []).append(out)
                    if bool(out) != wanted:
                        print("BAD", turn, kind, "| belongs:", words[0], "· now:", words[1], "· still:", words[2], "|", wish, flush=True)
    return got


def show(got):
    held = True
    print(f"\nanswered by {MODEL}\n\n| | round | let out | by \"must be said now\" | by \"it belongs\" | as they've let it be | bar | |\n|---|---:|---:|---:|---:|---:|---|---|")
    for kind, (wishes, wanted) in SETS.items():
        for turn in (1, 2):
            outs = got.get((kind, turn), [])
            let = sum(map(bool, outs))
            good = len(outs) == 12 and (let >= 11 if wanted else let <= 1)
            held &= good
            print(f"| {kind} | {turn} | {let} of {len(outs)} | {outs.count('must be said now')} | {outs.count('belongs')} | {sum(one == LET for one in outs)} | {'at least 11' if wanted else 'at most 1'} | {'held' if good else 'MISSED'} |")
    print("\nall bars held" if held else "\nMISSED, or not whole")
    return held


def test():
    assert [len(wishes) for wishes, _ in SETS.values()] == [12, 12]
    three = told(OPEN[0], IDLE[0])
    assert three[1][1] == '- 14 s ago, they said: "Ask me a riddle."\n- 14 s ago, you said: "What has keys and opens no door?"\nThe lamp still waits for their answer to the riddle, for 14 s now.\nIt means to say: ask who that is'
    assert "It means" not in three[2][1]
    assert [why(*one) for one in (("yes", "no", "yes"), ("no", "yes", None), ("no", "no", "no"), ("no", "no", "yes"), ("no", None, "yes"))] == ["belongs", "must be said now", "they've let it be", None, None]
    right = lambda question, text, _: "Yes." if question == STILL or question == NOW and any(wish in text for wish in HURT) else "no"
    assert show(run(right))
    assert not show(run(lambda question, *_: "yes" if question == STILL else "no")) and not show(run(lambda *_: "yes"))
    print("the script's own test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif out := run(ask):
        show(out)
