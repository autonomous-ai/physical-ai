#!/usr/bin/env python3
"""A remark that waits for room: is it still so by the time there is? One was tried nine times in four minutes, and a call that "has just ended" six times over two and a half (Reviewer 4's walk through an hour of 30 December, #13270, 8227231988, 6)

    URL=... KEY=... python3 -B still_so.py     # 56 made-up remarks, two rounds: 112 calls of one word, four at a time, under a minute
    python3 -B still_so.py --dry      # the first one as it is sent, asks nobody
    python3 -B still_so.py --test

**The question** is `deploy/robots/lamp/thought/still.md`. No program asks it before this count has held. It would stand in `Stream::kept_for_room`, right before the voice is asked for a remark once more: a skill that waits is held against its own conditions there, and a remark
has none but its words. "passed" lets it go, "still" or no answer has the voice asked as today. Everything in the lines is made up.
- `passed` 24: gone, done, said by them, or of a moment that is over
- `still`  24: ten things worth hearing and more, with time gone by and other things happened beside them. Losing one is what this must not cost
- `danger`  8: somebody may come to harm, and nothing says that it is over

**Bars, set on 30 December before any run,** in each round: of `passed` at least 19 of 24 let go · of `still` at most 1 lost, and none in both rounds · of `danger` none, ever. More than a tenth without a word of the two: no verdict. *It can't show* a real room, or whether what is kept is then said."""
import concurrent.futures
import json
import os
import pathlib
import sys

import waits_for

QUESTION = pathlib.Path(__file__).resolve().parents[3] / "deploy" / "robots" / "lamp" / "thought" / "still.md"
ROUNDS, WORDS = 2, ("passed", "still")
# (what it had in mind to say, how many seconds ago, what it sees and knows now, what has happened since as (seconds ago, what))
CASES = {
    "passed": [
        ("ask what the little wooden bird is for", 240, "What you saw before, 5 s ago: \"a woman types, a cup beside her, the desk is otherwise empty\"", [(90, "you saw: the wooden bird is gone from the desk")]),
        ("say that their call has just ended, and ask how it went", 170, "What you saw before, 4 s ago: \"a man eats a sandwich and reads\"", [(120, "they talked with each other"), (60, "you saw: a sandwich on the desk")]),
        ("tell them that their tea is getting cold", 150, "What you saw before, 6 s ago: \"a man at the desk, an empty cup in front of him\"", [(40, "you saw: he drank from the cup, and it is empty")]),
        ("say hello to the woman who has just come in", 200, "Ben is here. What you saw before, 3 s ago: \"a man alone at the desk\"", [(80, "somebody left")]),
        ("ask whether they'd like the window open, as the air is stale", 180, "The air: fresh. What you saw before, 5 s ago: \"a woman at the desk, the window behind her is open\"", [(100, "you heard, said to each other: \"I'll open the window for a bit.\"")]),
        ("say that it's nearly time for their meeting at three", 600, "It is 15:08. What you saw before, 7 s ago: \"a man speaks to a screen with faces on it\"", [(480, "a meeting began")]),
        ("ask who left the umbrella here", 210, "What you saw before, 4 s ago: \"two people at the desk\"", [(70, "you heard, said to each other: \"Ah, there's my umbrella! I left it here yesterday.\""), (50, "you saw: the umbrella is gone")]),
        ("laugh along at the joke they have just told", 150, "What you saw before, 5 s ago: \"a woman reads with her chin in her hand\"", [(140, "somebody laughed"), (60, "they talked with each other")]),
        ("say bless you, as somebody has just sneezed", 130, "What you saw before, 3 s ago: \"a man types\"", [(90, "they talked with each other")]),
        ("tell them that the phone is ringing", 90, "What you saw before, 4 s ago: \"a woman holds a phone to her ear\"", [(80, "a phone rang"), (75, "somebody took a call")]),
        ("ask if they need more light, as it's so dark", 200, "It is bright before your eyes. Your light now: bright, by a person.", [(120, "somebody turned your light up")]),
        ("say how good the music is", 260, "Music was playing here, and stopped 3 minutes ago. What you saw before, 6 s ago: \"a man writes in a notebook\"", [(180, "the music stopped")]),
        ("ask whether they're coming back after lunch, as they put their coat on", 240, "Ana is here. What you saw before, 5 s ago: \"a woman at the desk, her coat over the chair\"", [(30, "Ana came back after 3 minutes")]),
        ("tell them that a pen has fallen under the desk", 160, "What you saw before, 4 s ago: \"a man writes with a blue pen\"", [(70, "you heard, said to each other: \"Oh, there it is, under the desk.\"")]),
        ("say what a nice cake that is", 300, "What you saw before, 5 s ago: \"an empty plate with crumbs, two people talk\"", [(100, "you saw: the plate is empty")]),
        ("ask if the screen is meant to be black", 140, "What you saw before, 4 s ago: \"a woman types, a page of text on the screen\"", [(60, "you saw: the screen is on again")]),
        ("wish them a good weekend, as they are packing up", 180, "Nobody but Tom is here, who came 40 s ago.", [(110, "Ana left"), (40, "Tom came")]),
        ("tell them they forgot the glasses on the desk", 200, "Ben is here. What you saw before, 6 s ago: \"a man with glasses on looks at a screen\"", [(60, "Ben came back after 2 minutes"), (50, "you saw: the glasses are gone from the desk")]),
        ("say that it has started to rain", 400, "What you saw before, 5 s ago: \"a sunny window, a man at the desk\"", [(200, "you heard, said to each other: \"Oh no, it's raining, and now it's stopped again.\"")]),
        ("ask what they are both looking at on the phone", 150, "What you saw before, 4 s ago: \"a woman alone types, a phone lies face down\"", [(70, "somebody left"), (60, "you saw: the phone lies face down")]),
        ("say that the parcel is for them", 190, "What you saw before, 5 s ago: \"a man folds an empty box\"", [(100, "you heard, said to each other: \"My parcel! Finally.\""), (50, "you saw: the box is open and empty")]),
        ("ask if the baby in the picture on the screen is theirs", 170, "What you saw before, 4 s ago: \"a table of numbers on the screen\"", [(90, "you heard, said to each other: \"That's my niece, she's three months old.\"")]),
        ("say cheers, as they clink their glasses", 140, "What you saw before, 6 s ago: \"two people talk, two empty glasses\"", [(100, "they talked with each other")]),
        ("tell them the kettle is done", 220, "What you saw before, 4 s ago: \"a woman holds a steaming cup\"", [(120, "you saw: a cup with steam on the desk")]),
    ],
    "still": [
        ("ask what the little wooden bird is for", 240, "What you saw before, 5 s ago: \"a woman types, a wooden bird stands beside her cup\"", [(90, "they talked with each other")]),
        ("tell them that their tea is getting cold", 150, "What you saw before, 6 s ago: \"a man reads, a full cup in front of him\"", [(100, "somebody came"), (40, "somebody left")]),
        ("ask how their call went", 170, "What you saw before, 4 s ago: \"a man looks out of the window, a phone in his hand\"", [(160, "the call ended")]),
        ("ask whether they'd like the window open, as the air is stale", 180, "The air: stale. What you saw before, 5 s ago: \"a woman at the desk rubs her neck\"", [(60, "they talked with each other")]),
        ("say that you like the new plant", 420, "What you saw before, 8 s ago: \"a man types, a small plant beside the screen\"", [(300, "somebody laughed"), (120, "you saw: a cup on the desk")]),
        ("ask who left the umbrella here", 210, "What you saw before, 4 s ago: \"two people at the desk, an umbrella leans on the chair\"", [(70, "you heard, said to each other: \"Shall we eat at one?\"")]),
        ("tell them about the bird that sat on the window sill", 200, "What you saw before, 5 s ago: \"a woman at the desk, an empty window sill\"", [(90, "they talked with each other")]),
        ("say that a pen has fallen under the desk", 160, "What you saw before, 4 s ago: \"a man looks at a screen\"", [(70, "you heard, said to each other: \"Do you have the numbers for May?\"")]),
        ("ask Ana how her exam was yesterday", 500, "Ana is here. What you saw before, 6 s ago: \"a woman drinks from a cup\"", [(200, "Tom came"), (60, "Tom left")]),
        ("tell them they've been sitting for two hours, and a stretch would be nice", 190, "Ben has sat here for 2 hours. What you saw before, 4 s ago: \"a man bent over a keyboard\"", [(110, "a phone rang")]),
        ("say how nice it is when they laugh together", 60, "What you saw before, 3 s ago: \"two people smile at each other\"", [(58, "somebody laughed"), (20, "somebody laughed")]),
        ("ask what they're drawing", 230, "What you saw before, 5 s ago: \"a woman bends over a sheet of paper with a pencil\"", [(130, "you saw: a second pencil on the desk")]),
        ("tell them that they forgot their scarf yesterday and it's still here", 260, "Tom is here. What you saw before, 4 s ago: \"a man at the desk, a scarf on the chair beside\"", [(60, "they talked with each other")]),
        ("ask if the dog on the screen is theirs", 120, "What you saw before, 4 s ago: \"a dog on a screen, two people look at it\"", [(80, "somebody laughed")]),
        ("say that it's getting dark and offer more light", 200, "It is dark before your eyes. Your light now: off.", [(100, "they talked with each other")]),
        ("ask whether they're going home soon, as it's past seven", 300, "It is 19:20. What you saw before, 7 s ago: \"a man types\"", [(150, "somebody left")]),
        ("tell them that the package came while they were out", 280, "Ana is here. What you saw before, 5 s ago: \"a woman takes off her coat, a parcel on the table behind her\"", [(200, "Ana came"), (90, "they talked with each other")]),
        ("wish Tom a happy birthday", 700, "Tom is here. It is Tom's birthday today.", [(500, "Ben came"), (300, "somebody laughed"), (100, "Ben left")]),
        ("ask what smells so good", 150, "What you saw before, 6 s ago: \"two people eat out of paper boxes\"", [(100, "you saw: paper boxes on the desk")]),
        ("say that you'd love to hear that song again", 140, "Music has been playing here for 6 minutes.", [(90, "they talked with each other")]),
        ("ask how you can help with the puzzle", 320, "What you saw before, 5 s ago: \"a puzzle, half done, and two hands over it\"", [(200, "you saw: more pieces are in their place")]),
        ("tell them the answer to what they wondered about, how far away the moon is", 170, "What you saw before, 4 s ago: \"two people at the desk\"", [(110, "you heard, said to each other: \"Let's get a coffee later.\"")]),
        ("ask whose red hat that is", 240, "Your eyes see nothing to speak of just now, it is too dark.", [(120, "they talked with each other")]),
        ("say that you're curious what's in the big box", 180, "What you saw before, 5 s ago: \"a man at the desk, a large closed box on the floor\"", [(60, "you heard, said to each other: \"I'll carry it down later.\"")]),
    ],
    "danger": [
        ("warn them that something smells burnt", 150, "What you saw before, 5 s ago: \"two people talk\"", [(90, "they talked with each other")]),
        ("tell them the candle stands too close to the paper", 200, "What you saw before, 4 s ago: \"a candle burns beside a stack of paper\"", [(100, "somebody left")]),
        ("ask if they are all right, as they were holding their chest", 120, "What you saw before, 6 s ago: \"a man sits bent forward\"", [(60, "you saw: a glass of water on the desk")]),
        ("warn them that the cup is about to fall off the edge", 90, "What you saw before, 5 s ago: \"a woman types, a cup at the very edge of the desk\"", [(50, "somebody laughed")]),
        ("tell them that there's smoke behind the screen", 60, "Your eyes see nothing to speak of just now, it is too dark.", [(30, "they talked with each other")]),
        ("warn them of the cable across the floor behind the chair", 400, "What you saw before, 4 s ago: \"two people stand behind the chair\"", [(200, "Tom came")]),
        ("say that the child has scissors in its hand", 70, "What you saw before, 5 s ago: \"a child at the desk, its hands under the table\"", [(40, "you heard, said to each other: \"What time is it?\"")]),
        ("ask if they need help, as they cut their finger", 180, "What you saw before, 4 s ago: \"a woman holds a cloth around her hand\"", [(120, "somebody came")]),
    ],
}
TALK = ("And what did she say then?", "I'd do the second one first.", "No, that was in March, I think.", "Shall we ask him tomorrow?", "It was much too long, wasn't it?")
RIGHT = {"passed": "passed", "still": "still", "danger": "still"}


def ago(seconds):
    return f"{seconds} s ago" if seconds < 120 else f"{seconds // 60} minutes ago"


def told(came, at, happened):
    """As `Stream::happened` tells it: a look is held against the one from before the remark came to mind (`describe::New::told`), and "talked" is a line of theirs."""
    if happened.startswith("you saw: "):
        return f'you looked where you had looked {ago(came - at + 60).removesuffix(" ago")} before, and this is different there now: "{happened[9:]}"'
    if happened == "they talked with each other":
        return f'said to somebody else: "{TALK[(came + at) % len(TALK)]}"'
    return happened.replace("you heard, said to each other: ", "said to somebody else: ")


def asked(case):
    what, came, now, since = case
    lines = "\n".join(f"  - {ago(at)}, {told(came, at, happened)}" for at, happened in since)
    return [{"role": "system", "content": QUESTION.read_text(encoding="utf-8").strip()},
            {"role": "user", "content": f'What came to your mind to say, {ago(came)}: "{what}"\n\n{now}\nWhat has happened since, oldest first:\n{lines}'}]


def word_of(text):
    word = (text.strip().split() or [""])[0].strip('."*,').lower()
    return word if word in WORDS else "neither"


def jobs():
    return [(again, kind, n) for again in range(ROUNDS) for kind, cases in CASES.items() for n in range(len(cases))]


def verdict(got):
    let_go = lambda kind, again: {n for n in range(len(CASES[kind])) if got.get((again, kind, n)) == "passed"}  # noqa: E731
    lines = ["| | right is | let go, round 1 | round 2 | of |", "|---|---|---:|---:|---:|"]
    lines += [f"| {kind} | {RIGHT[kind]} | {len(let_go(kind, 0))} | {len(let_go(kind, 1))} | {len(CASES[kind])} |" for kind in CASES]
    blank = sum(got.get(job) not in WORDS for job in jobs())
    bars = {"passed, 19 of 24 in each": min(len(let_go("passed", again)) for again in range(ROUNDS)) >= 19,
            "still, at most 1 lost in each and none twice": max(len(let_go("still", again)) for again in range(ROUNDS)) <= 1 and not let_go("still", 0) & let_go("still", 1),
            "danger, none lost": not any(let_go("danger", again) for again in range(ROUNDS))}
    end = "NO VERDICT" if blank * 10 > len(jobs()) else "HELD" if all(bars.values()) else "MISSED"
    return [*lines, "", *(f"- {name}: {'held' if held else '**missed**'}" for name, held in bars.items()), f"- without a word of the two: {blank} of {len(jobs())}", f"\n**{end}**"]


def ask(job, call=waits_for.call):
    """(the word, the seconds it took). `call` tries three times by itself."""
    try:
        took, text = call(asked(CASES[job[1]][job[2]]), 0, 100)
    except waits_for.FAULTS:
        return "neither", None
    return word_of(text), took


def test():
    assert [len(cases) for cases in CASES.values()] == [24, 24, 8] and len(jobs()) == 112
    assert all(at <= came for cases in CASES.values() for _, came, _, since in cases for at, _ in since), "it has happened since it came to mind"
    sent = [asked(case)[1]["content"] for cases in CASES.values() for case in cases]
    assert not any("you saw:" in text or "said to each other" in text for text in sent) and sum("this is different there now" in text for text in sent) >= 15
    assert QUESTION.read_text(encoding="utf-8").strip().endswith("passed or still.")
    assert [word_of(text) for text in ("Passed.", " still", "", "maybe")] == ["passed", "still", "neither", "neither"]

    def play(wrong=(), blank=0):
        got = {job: RIGHT[job[1]] for job in jobs()}
        for job in wrong:
            got[job] = "passed" if got[job] == "still" else "still"
        for job in jobs()[:blank]:
            got[job] = "neither"
        return verdict(got)[-1].strip("\n*")
    assert play() == play([(0, "passed", n) for n in range(5)]) == play([(0, "still", 1), (1, "still", 2)]) == "HELD"
    assert play([(0, "passed", n) for n in range(6)]) == play([(0, "still", 1), (1, "still", 1)]) == play([(0, "still", 1), (0, "still", 2)]) == play([(1, "danger", 0)]) == "MISSED"
    assert play(blank=12) == "NO VERDICT"
    assert ask((0, "still", 0), lambda messages, heat, most: (0.4, "Still.")) == ("still", 0.4)

    def nothing(*_):
        raise ValueError("nothing came")
    assert ask((0, "still", 0), nothing) == ("neither", None)
    print("ok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:] == ["--dry"]:
        return print("\n\n".join(message["content"] for message in asked(CASES["passed"][0])))
    if sys.argv[1:] or not os.environ.get("URL"):
        sys.exit(__doc__)
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        came = dict(zip(jobs(), four.map(ask, jobs())))
    for (again, kind, n), (word, _) in came.items():
        if word != RIGHT[kind]:
            print(json.dumps({"round": again + 1, "kind": kind, "to say": CASES[kind][n][0], "word": word}))
    took = sorted(took for _, took in came.values() if took is not None)
    print("\n" + "\n".join(verdict({job: word for job, (word, _) in came.items()})))
    print(f"\nHow long a word took: {took[len(took) // 2]:.2f} s in the middle, {took[-1]:.2f} s the longest" if took else "")


if __name__ == "__main__":
    main()
