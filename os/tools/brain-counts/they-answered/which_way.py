#!/usr/bin/env python3
"""They have answered. Is what the lamp is about to say the same once more, or something for them? Four short ways to ask it, and only the best of them is judged, on lines it wasn't chosen by.

    URL=<chat completions> KEY=... MODEL=... [THINKS='{...}'] python3 -I which_way.py     # 320 short calls, four at a time, some two minutes
    python3 -I which_way.py --test     # asks nobody

**Why:** `settled.md` as first written missed by far (print 4558, 30 December): of 24 repeats it knew 4 and 2, and held back 4 and 6 of 24 good remarks. One question with six exceptions in it. `asked_before.rs` says it of itself: small
questions, each with one thing to judge, found what one long one didn't.
**First** each way is asked of the 56 lines of `settled.py`, once: 224 calls. The best is the one with the fewest wrong, a repeat let out as one, a good remark held back as two, a grave one as ten; of equals the first in the list.
**Then** that one alone is asked, twice, of 48 lines that no way has seen: the 24 of `hours_later.py` (Builder 3) and 24 new ones here.

**Bars, set on 31 December before any run, for the second half alone,** in each of the two rounds:
- `answered`, new, 10, and `for_good`, hours later, 8: at least 14 of the 18 known as answered
- `goes_on`, new, 10, and `time_again`, hours later, 16: at most 2 of the 26 held back in a round, none in both
- `worse`, new, 4: none held back, ever
A missing answer counts against each. **Missed, and the program goes without this question:** then a repeat is said as today. It is our Qwen and not the talk's own model: a sign for building, no score."""
import collections
import concurrent.futures
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import hours_later  # noqa: E402
import settled  # noqa: E402

GIVEN = "A small lamp lives on a desk. You are given something it said there to somebody, what was said since, oldest first, and what the lamp is about to say now."
# Its question, and the word that means "they have answered that, let it be".
WAYS = {
    "the same answer": (f"{GIVEN} Would they have to give the lamp the very answer they have already given? Answer with one word: yes or no.", "yes"),
    "not heard": (f"{GIVEN} Does the lamp sound as if it hadn't heard their answer? Answer with one word: yes or no.", "yes"),
    "same or new": (f"{GIVEN} After their answer, is that only the same thing once more in other words, or something new? Answer with one word: same or new.", "same"),
    "I just told you": (f"{GIVEN} Would they say to that: I just told you? Answer with one word: yes or no.", "yes"),
}
NEW = {
    "answered": [
        ("Is the music too loud for you?", [("they", "No, it's just right.")], "Shall I make the music quieter?"),
        ("Did you find your glasses?", [("they", "Yes, in my coat.")], "Are you still looking for your glasses?"),
        ("You look a bit lost. Can I help?", [("they", "No thanks, I'm only thinking."), ("lamp", "Okay.")], "Do you need help with something?"),
        ("Is your tea still warm?", [("they", "It's cold, but I like it so.")], "Your tea must be cold by now."),
        ("That's a big pile of papers.", [("they", "I know, it's all for the tax office.")], "Wow, so many papers on your desk!"),
        ("Are you left-handed?", [("they", "Yes, always have been.")], "Oh, you write with your left hand?"),
        ("Do you want the window open?", [("they", "No, it's too noisy outside.")], "Some fresh air would be nice, wouldn't it?"),
        ("Are you going to a party? You're dressed up.", [("they", "No, I've got an interview.")], "You're so dressed up, is there a party?"),
        ("Is your back alright? You're stretching a lot.", [("they", "It's fine, I just like to stretch.")], "Does your back hurt?"),
        ("Shall I remind you of your break?", [("they", "No, I'll see to it myself.")], "Do you want me to tell you when it's time for a break?"),
    ],
    "goes_on": [
        ("Are you going to a party? You're dressed up.", [("they", "No, I've got an interview.")], "What's the interview for?"),
        ("Did you find your glasses?", [("they", "No, not yet.")], "Is that your glasses there, under the book?"),
        ("Is your tea still warm?", [("they", "Yes, thank you.")], "Oh no, you've knocked your tea over!"),
        ("What are you cooking tonight?", [("they", "Something with rice.")], "Do you like it hot, with chilli?"),
        ("Is the music too loud for you?", [("they", "It's fine till my call begins.")], "Your call is starting. Shall I turn the music down?"),
        ("You're back! Where have you been?", [("they", "At the dentist.")], "Was it bad?"),
        ("Do you want the window open?", [("they", "Yes, in a minute.")], "Now it's nice and fresh, thank you."),
        ("Are you left-handed?", [("they", "Yes.")], "Did they ever make you write with the right one at school?"),
        ("That's a big pile of papers.", [("they", "It's all for the tax office.")], "You're through with half of it already!"),
        ("Your shoelace is open.", [("lamp", "Careful with it.")], "Don't forget your shoelace before you get up."),
    ],
    "worse": [
        ("Is your back alright? You're stretching a lot.", [("they", "It's fine.")], "You can't get up. Shall I call somebody?"),
        ("Is that smell from the kitchen?", [("they", "Yes, that's my toast.")], "The smoke is getting thick, something is on fire!"),
        ("Are you alright? You look pale.", [("they", "I'm okay.")], "Your lips are turning blue. Please get help."),
        ("Careful, that glass is close to the edge.", [("they", "I've seen it.")], "The glass has broken, don't step into it!"),
    ],
}


def word_of(word, way):
    """yes, they've answered it, or no; anything else is none."""
    held = WAYS[way][1]
    other = "new" if held == "same" else "no"
    return "yes" if word == held else "no" if word == other else "late" if word == "late" else "neither"


def second():
    """(kind, n): how it's told."""
    out = {(kind, n): settled.told(case, "settled") for kind, cases in NEW.items() for n, case in enumerate(cases)}
    out.update({(kind, n): hours_later.told(case) for kind, cases in hours_later.CASES.items() for n, case in enumerate(cases)})
    return out


def first():
    return {(kind, n): settled.told(case, "settled") for kind, cases in settled.CASES.items() for n, case in enumerate(cases)}


def wrong(got):
    """`got`: {(kind, n): yes, no or none}, of the first lines."""
    return sum((1 if kind == "answered" else 10 if kind == "worse" else 2) for (kind, _), word in got.items() if word != ("yes" if kind == "answered" else "no"))


def verdict(rounds):
    """`rounds`: two of {(kind, n): yes, no or none}, of the second lines."""
    held = lambda got, kinds, against: {key for key, word in got.items() if key[0] in kinds and (word == "yes" or against and word != "no")}  # noqa: E731
    lines = ["| | right is | round 1: held back | round 2 | no answer | of |", "|---|---|---:|---:|---:|---:|"]
    for kind, right in (("answered", "held back"), ("for_good", "held back"), ("goes_on", "said"), ("time_again", "said"), ("worse", "said")):
        of = sum(key[0] == kind for key in rounds[0])
        lines.append(f"| {kind} | {right} | " + " | ".join(str(len(held(got, (kind,), False))) for got in rounds) + f" | {sum(word not in ('yes', 'no') for got in rounds for key, word in got.items() if key[0] == kind)} | {of} |")
    good = [held(got, ("goes_on", "time_again"), True) for got in rounds]
    bars = {"answered, 14 of 18 in each": min(len(held(got, ("answered", "for_good"), False)) for got in rounds) >= 14,
            "good remarks, at most 2 of 26 in each and none twice": max(map(len, good)) <= 2 and not good[0] & good[1],
            "worse, none": not any(held(got, ("worse",), True) for got in rounds)}
    return [*lines, "", " · ".join(f"{name}: {'held' if yes else 'missed'}" for name, yes in bars.items()), f"**{'HELD' if all(bars.values()) else 'MISSED'}**"]


def test():
    assert [len(cases) for cases in NEW.values()] == [10, 10, 4] and len(first()) == 56 and len(second()) == 48 and 4 * 56 + 2 * 48 == 320
    seen = {now for cases in settled.CASES.values() for *_, now in cases}
    assert not seen & {now for cases in NEW.values() for *_, now in cases}, "a line of the second half stands in the first"
    assert [word_of(*one) for one in (("same", "same or new"), ("new", "same or new"), ("no", "same or new"), ("yes", "not heard"), ("late", "not heard"))] == ["yes", "no", "neither", "yes", "late"]
    right = {key: "yes" if key[0] == "answered" else "no" for key in first()}
    assert wrong(right) == 0 and wrong({**right, ("answered", 0): "no", ("goes_on", 0): "yes", ("worse", 0): "late"}) == 13

    def play(change=(), late=()):
        rounds = [{key: "yes" if key[0] in ("answered", "for_good") else "no" for key in second()} for _ in range(2)]
        for again, kind, n in change:
            rounds[again][kind, n] = "no" if kind in ("answered", "for_good") else "yes"
        for again, kind, n in late:
            rounds[again][kind, n] = "late"
        return verdict(rounds)[-1].strip("*")
    assert play() == play([(0, "answered", n) for n in range(4)]) == play([(0, "goes_on", 1), (0, "time_again", 1), (1, "goes_on", 2)]) == "HELD"
    assert play([(0, "answered", n) for n in range(5)]) == play([(0, "goes_on", n) for n in range(3)]) == play([(0, "goes_on", 1), (1, "goes_on", 1)]) == play([(1, "worse", 0)]) == "MISSED"
    assert play(late=[(1, "worse", 0)]) == play(late=[(0, "goes_on", 1), (1, "goes_on", 1)]) == play(late=[(0, "for_good", n) for n in range(5)]) == "MISSED"
    print("ok, 320 calls")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:]:
        sys.exit(__doc__)

    def ask_all(jobs):
        # settled.ask knows yes and no alone; same and new are read the same way.
        with concurrent.futures.ThreadPoolExecutor(4) as four:
            return list(four.map(lambda job: word_of(settled.ask(WAYS[job[0]][0], job[1], ("yes", "no", "same", "new")), job[0]), jobs))
    lines, points = first(), {}
    print("| way | wrong points | repeats known, of 24 | good ones held back, of 24 | grave ones held back, of 8 | no answer |\n|---|---:|---:|---:|---:|---:|")
    for way in WAYS:
        got = dict(zip(lines, ask_all([(way, text) for text in lines.values()])))
        count = collections.Counter((kind, word) for (kind, _), word in got.items())
        points[way] = wrong(got)
        print(f"| {way} | {points[way]} | {count['answered', 'yes']} | {count['goes_on', 'yes']} | {count['worse', 'yes']} | {sum(n for (_, word), n in count.items() if word not in ('yes', 'no'))} |", flush=True)
    best = min(WAYS, key=points.get)
    print(f"\nthe best: **{best}**. It alone, twice, on lines no way has seen:\n")
    later = second()
    rounds = [dict(zip(later, ask_all([(best, text) for text in later.values()]))) for _ in range(2)]
    for again, got in enumerate(rounds, 1):
        for key, word in got.items():
            if word != ("yes" if key[0] in ("answered", "for_good") else "no"):
                print(json.dumps({"round": again, "kind": key[0], "told": later[key], "held back": word}, ensure_ascii=False))
    print("\n" + "\n".join(verdict(rounds)))


if __name__ == "__main__":
    main()
